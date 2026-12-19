//! Statement and control-flow lowering for the whole-function JIT (spec §19.2): bindings,
//! assignments (scalar, indexed, sliced), `if`, `while`, and `for`. Anything outside the numeric
//! subset makes the lowering return `None`, and the caller stays on the interpreter.

use super::*;

impl Lowerer {
    pub(super) fn block(&mut self, block: &Block, tail: bool) -> Option<()> {
        let n = block.stmts.len();
        for (i, s) in block.stmts.iter().enumerate() {
            self.stmt(s, tail && i + 1 == n)?;
        }
        if n == 0 && tail {
            return None;
        }
        Some(())
    }

    fn stmt(&mut self, s: &Stmt, tail: bool) -> Option<()> {
        match s {
            Stmt::Let { pat, value, .. } => {
                let aliases = matches!(&value.kind, ExprKind::Path { .. });
                let v = self.expr(value)?;
                self.bind_pat(pat, v, aliases)
            }
            Stmt::Const { name, value, .. } => {
                let aliases = matches!(&value.kind, ExprKind::Path { .. });
                let v = self.expr(value)?;
                let slot = self.binding_slot(v, aliases)?;
                self.bind(&name.value, slot);
                Some(())
            }
            Stmt::Assign {
                target, op, value, ..
            } => self.assign(target, *op, value),
            Stmt::Expr(e) => {
                if tail {
                    let v = self.expr(e)?;
                    self.ret_here(v)
                } else {
                    self.expr_stmt(e)
                }
            }
            Stmt::Return { value, .. } => {
                let v = self.expr(value.as_ref()?)?;
                self.ret_here(v)
            }
            Stmt::If {
                cond,
                then,
                elifs,
                else_,
                ..
            } => self.lower_if(cond, then, elifs, else_.as_ref()),
            Stmt::While { cond, body, .. } => self.lower_while(cond, body),
            Stmt::For {
                pat, iter, body, ..
            } => {
                let (
                    prima_syntax::ast::Pattern::Binding(var),
                    prima_syntax::ast::ForIter::Range { start, end, step },
                ) = (pat, iter)
                else {
                    return None;
                };
                self.lower_for(var, start, end, step.as_ref(), body)
            }
            _ => None,
        }
    }

    /// A statement-position expression: `local.push(v)` (discarded), `local.len()` (discarded), or
    /// any pure expression (discarded). Calls with unknown effects make the lowering bail.
    fn expr_stmt(&mut self, e: &Expr) -> Option<()> {
        if let ExprKind::MethodCall {
            receiver,
            name,
            args,
        } = &e.kind
        {
            match name.value.as_str() {
                "push" => {
                    let arr = self.array_of(receiver)?;
                    let arg = args.first()?;
                    self.push_into(arr, arg)?;
                    return Some(());
                }
                "len" => {
                    let (arr, _) = self.array_of(receiver)?;
                    let dst = self.alloc(Some(SlotType::Scalar(ScalarType::I64)));
                    self.emit(IrOp::ArrayLen { dst, arr });
                    return Some(());
                }
                _ => return None,
            }
        }
        // A bare expression with no observable effect.
        let _ = self.expr(e)?;
        Some(())
    }

    fn bind_pat(&mut self, pat: &Pattern, v: Val, aliases: bool) -> Option<()> {
        match pat {
            Pattern::Binding(name) => {
                let slot = self.binding_slot(v, aliases)?;
                self.bind(&name.value, slot);
                Some(())
            }
            Pattern::Wildcard(_) => Some(()),
            _ => None,
        }
    }

    /// Slot to bind a name to. Binding one local array to another (`let b = a`) must copy the buffer
    /// (spec §11.3 value semantics): the JIT arena has no reference count, so sharing the header would
    /// make `b[i] = v` mutate `a` as well.
    fn binding_slot(&mut self, v: Val, aliases: bool) -> Option<u16> {
        if !aliases {
            return Some(v.slot());
        }
        let Val::Array(src) = v else {
            return Some(v.slot());
        };
        match self.var_type(src) {
            Some(SlotType::Array(et)) => {
                let dst = self.alloc(Some(SlotType::Array(et)));
                self.ops.push(IrOp::ArrayCopy { dst, src });
                Some(dst)
            }
            // An unresolved empty array has no elements to share yet: give the copy its own buffer.
            None => {
                let dst = self.alloc(None);
                self.ops.push(IrOp::NewArray {
                    dst,
                    elem: ElemType::F64,
                });
                Some(dst)
            }
            Some(SlotType::Scalar(_)) => None,
        }
    }

    fn assign(&mut self, target: &Expr, op: AssignOp, value: &Expr) -> Option<()> {
        match &target.kind {
            ExprKind::Path { segments } if segments.len() == 1 => {
                let slot = self.lookup(&segments[0].value)?;
                let ty = slot_scalar_type(self.var_type(slot)?)?;
                let v = self.expr(value)?.scalar()?;
                let (src, _) = self.coerce(v, ty)?;
                match op {
                    AssignOp::Assign => {
                        self.emit(IrOp::Copy { dst: slot, src });
                    }
                    AssignOp::AddAssign | AssignOp::SubAssign => {
                        let iop = if op == AssignOp::AddAssign {
                            IntOp::Add
                        } else {
                            IntOp::Sub
                        };
                        let fop = if op == AssignOp::AddAssign {
                            FloatOp::Add
                        } else {
                            FloatOp::Sub
                        };
                        self.emit_bin_into(slot, slot, src, ty, iop, fop);
                    }
                }
                Some(())
            }
            ExprKind::Index { base, index } => {
                let arr = self.array_of(base)?;
                let elem = arr.1?;
                if index.items.len() != 1 {
                    return None;
                }
                match &index.items[0] {
                    IndexItem::Elem(ie) => {
                        let idx = self.expr(ie)?.scalar()?;
                        let (idx_slot, _) = self.coerce(idx, ScalarType::I64)?;
                        let et = elem_scalar(elem);
                        match op {
                            AssignOp::Assign => {
                                let v = self.expr(value)?;
                                match (v, elem) {
                                    (Val::Scalar(src, sty), _) => {
                                        let (src, _) = self.coerce((src, sty), et)?;
                                        self.emit(IrOp::ArraySet {
                                            arr: arr.0,
                                            idx: idx_slot,
                                            src,
                                        });
                                        Some(())
                                    }
                                    _ => None,
                                }
                            }
                            // `a[i] += v` / `a[i] -= v` (spec §11.3): read the current element,
                            // combine, and store it back through the same index register (CoW is
                            // irrelevant here because the array slot is the sole handle the JIT can
                            // mutate).
                            AssignOp::AddAssign | AssignOp::SubAssign => {
                                let cur = self.alloc(Some(SlotType::Scalar(et)));
                                self.emit(IrOp::ArrayGet {
                                    dst: cur,
                                    arr: arr.0,
                                    idx: idx_slot,
                                });
                                let (rhs, rty) = self.expr(value)?.scalar()?;
                                let (rhs, _) = self.coerce((rhs, rty), et)?;
                                let (iop, fop) = if op == AssignOp::AddAssign {
                                    (IntOp::Add, FloatOp::Add)
                                } else {
                                    (IntOp::Sub, FloatOp::Sub)
                                };
                                self.emit_bin_into(cur, cur, rhs, et, iop, fop);
                                self.emit(IrOp::ArraySet {
                                    arr: arr.0,
                                    idx: idx_slot,
                                    src: cur,
                                });
                                Some(())
                            }
                        }
                    }
                    // `a[lo..hi] = rhs` (spec §11.3): the splice helper allocates a fresh buffer and
                    // returns the new header; an invalid range deopts to the interpreter.
                    IndexItem::Slice { start, end } => {
                        if op != AssignOp::Assign {
                            return None;
                        }
                        let lo = match start {
                            Some(e) => {
                                let (slot, ty) = self.expr(e)?.scalar()?;
                                self.coerce((slot, ty), ScalarType::I64)?.0
                            }
                            None => self.i64_const(0),
                        };
                        // `i64::MAX` is the "omitted end" sentinel understood by `pj_array_splice`.
                        let hi = match end {
                            Some(e) => {
                                let (slot, ty) = self.expr(e)?.scalar()?;
                                self.coerce((slot, ty), ScalarType::I64)?.0
                            }
                            None => self.i64_const(i64::MAX),
                        };
                        // An empty literal has no element type of its own; give it the target's type so
                        // the IR still has a fully resolved slot table.
                        let (src, src_elem) = if matches!(&value.kind, ExprKind::Array(items) if items.is_empty())
                        {
                            let dst = self.alloc(Some(SlotType::Array(elem)));
                            self.ops.push(IrOp::NewArray { dst, elem });
                            (dst, Some(elem))
                        } else {
                            self.array_of(value)?
                        };
                        if let Some(se) = src_elem
                            && se != elem
                        {
                            return None;
                        }
                        self.ops.push(IrOp::ArraySplice {
                            arr: arr.0,
                            lo,
                            hi,
                            src,
                        });
                        Some(())
                    }
                }
            }
            _ => None,
        }
    }

    fn lower_if(
        &mut self,
        cond: &Expr,
        then: &Block,
        elifs: &[(Expr, Block)],
        else_: Option<&Block>,
    ) -> Option<()> {
        let (c, cty) = self.expr(cond)?.scalar()?;
        if cty != ScalarType::Bool {
            return None;
        }
        let else_branch = self.branch(c, true);
        self.push_scope();
        self.block(then, false)?;
        self.pop_scope();
        let end_jump = self.jump();
        self.patch(else_branch, self.ops.len());
        match elifs.split_first() {
            Some(((c2, b2), rest)) => self.lower_if(c2, b2, rest, else_)?,
            None => {
                if let Some(e) = else_ {
                    self.push_scope();
                    self.block(e, false)?;
                    self.pop_scope();
                }
            }
        }
        self.patch(end_jump, self.ops.len());
        Some(())
    }

    fn lower_while(&mut self, cond: &Expr, body: &Block) -> Option<()> {
        let header = self.ops.len();
        let (c, cty) = self.expr(cond)?.scalar()?;
        if cty != ScalarType::Bool {
            return None;
        }
        let exit = self.branch(c, true);
        self.push_scope();
        self.block(body, false)?;
        self.pop_scope();
        self.ops.push(IrOp::Jump {
            target: header as u32,
        });
        let end = self.ops.len();
        self.patch(exit, end);
        Some(())
    }

    fn lower_for(
        &mut self,
        var: &prima_syntax::ast::Spanned<String>,
        lo: &Expr,
        hi: &Expr,
        step: Option<&Expr>,
        body: &Block,
    ) -> Option<()> {
        // Range bounds are evaluated once, in the enclosing scope, before the loop variable is
        // bound (spec §14/§12.2). Only a literal integer step is JIT-lowered; a dynamic step makes
        // the whole function decline so the AST keeps its semantics.
        let step_val = match step {
            None => 1,
            Some(s) => int_constant(s)?,
        };
        self.push_scope();
        let (lo_slot, lo_ty) = self.expr(lo)?.scalar()?;
        let (lo_slot, _) = self.coerce((lo_slot, lo_ty), ScalarType::I64)?;
        let (hi_slot, hi_ty) = self.expr(hi)?.scalar()?;
        let (hi_slot, _) = self.coerce((hi_slot, hi_ty), ScalarType::I64)?;
        let i = self.alloc(Some(SlotType::Scalar(ScalarType::I64)));
        self.emit(IrOp::Copy {
            dst: i,
            src: lo_slot,
        });
        self.bind(&var.value, i);
        let header = self.ops.len();
        let c = self.alloc(Some(SlotType::Scalar(ScalarType::Bool)));
        self.emit(IrOp::IntCmp {
            dst: c,
            a: i,
            b: hi_slot,
            op: if step_val < 0 { CmpOp::Gt } else { CmpOp::Lt },
        });
        let exit = self.branch(c, true);
        self.block(body, false)?;
        self.emit(IrOp::IntBinImm {
            dst: i,
            a: i,
            v: step_val,
            op: IntOp::Add,
        });
        self.ops.push(IrOp::Jump {
            target: header as u32,
        });
        let end = self.ops.len();
        self.patch(exit, end);
        self.pop_scope();
        Some(())
    }
}
