//! Scalar expression lowering for the whole-function JIT (spec §19.2): literals, unary/binary
//! operations, `to_f64`, and the array reads/writes that produce or consume scalars.

use super::*;

impl Lowerer {
    pub(super) fn expr(&mut self, e: &Expr) -> Option<Val> {
        match &e.kind {
            ExprKind::Literal(lit) => self.literal(lit),
            ExprKind::Path { segments } if segments.len() == 1 => {
                let name = &segments[0].value;
                if let Some(slot) = self.lookup(name) {
                    return Some(match self.slot_types[slot as usize] {
                        Some(SlotType::Scalar(t)) => Val::Scalar(slot, t),
                        Some(SlotType::Array(_)) => Val::Array(slot),
                        None => Val::Array(slot),
                    });
                }
                // Built-in constants.
                let c = match name.as_str() {
                    "true" => Some(LitVal::Bool(true)),
                    "false" => Some(LitVal::Bool(false)),
                    "pi" => Some(LitVal::F64(std::f64::consts::PI)),
                    "e" => Some(LitVal::F64(std::f64::consts::E)),
                    "tau" => Some(LitVal::F64(std::f64::consts::TAU)),
                    _ => None,
                };
                c.map(|v| self.lit_val(v))
            }
            ExprKind::Binary { op, lhs, rhs } => self.binary(*op, lhs, rhs),
            ExprKind::Unary { op, operand } => self.unary(*op, operand),
            ExprKind::Call { callee, args } => self.call(callee, args),
            ExprKind::MethodCall {
                receiver,
                name,
                args,
            } => {
                // `local.len()` is the only array method usable as a value.
                if name.value == "len" && args.is_empty() {
                    let arr = self.array_of(receiver)?;
                    let dst = self.alloc(Some(SlotType::Scalar(ScalarType::I64)));
                    self.emit(IrOp::ArrayLen { dst, arr: arr.0 });
                    return Some(Val::Scalar(dst, ScalarType::I64));
                }
                None
            }
            ExprKind::Index { base, index } => {
                let arr = self.array_of(base)?;
                let et = arr.1?;
                if index.items.len() != 1 {
                    return None;
                }
                let IndexItem::Elem(ie) = &index.items[0] else {
                    return None;
                };
                let (idx, ity) = self.expr(ie)?.scalar()?;
                let (idx, _) = self.coerce((idx, ity), ScalarType::I64)?;
                let dst = self.alloc(Some(SlotType::Scalar(elem_scalar(et))));
                self.emit(IrOp::ArrayGet {
                    dst,
                    arr: arr.0,
                    idx,
                });
                Some(Val::Scalar(dst, elem_scalar(et)))
            }
            ExprKind::Array(items) => {
                let (slot, _) = self.array_literal(items)?;
                Some(Val::Array(slot))
            }
            _ => None,
        }
    }

    fn literal(&mut self, lit: &Literal) -> Option<Val> {
        match lit {
            Literal::Integer(text) => {
                let v = text.parse::<i64>().ok()?;
                Some(self.lit_val(LitVal::I64(v)))
            }
            Literal::Float(text) => {
                let v = text.parse::<f64>().ok()?;
                Some(self.lit_val(LitVal::F64(v)))
            }
            Literal::Bool(b) => Some(self.lit_val(LitVal::Bool(*b))),
            _ => None,
        }
    }

    fn lit_val(&mut self, v: LitVal) -> Val {
        let (ty, op) = match v {
            LitVal::I64(x) => (ScalarType::I64, IrOp::ConstI64 { dst: 0, v: x }),
            LitVal::F64(x) => (ScalarType::F64, IrOp::ConstF64 { dst: 0, v: x }),
            LitVal::Bool(x) => (ScalarType::Bool, IrOp::ConstBool { dst: 0, v: x }),
        };
        let dst = self.alloc(Some(SlotType::Scalar(ty)));
        let op = match op {
            IrOp::ConstI64 { v, .. } => IrOp::ConstI64 { dst, v },
            IrOp::ConstF64 { v, .. } => IrOp::ConstF64 { dst, v },
            IrOp::ConstBool { v, .. } => IrOp::ConstBool { dst, v },
            _ => unreachable!(),
        };
        self.ops.push(op);
        Val::Scalar(dst, ty)
    }

    fn unary(&mut self, op: UnOp, operand: &Expr) -> Option<Val> {
        let (src, ty) = self.expr(operand)?.scalar()?;
        let dst = self.alloc(Some(SlotType::Scalar(ty)));
        let op = match (op, ty) {
            (UnOp::Neg, ScalarType::I64) => IrOp::IntNeg { dst, src },
            (UnOp::Neg, ScalarType::F64) => IrOp::FloatNeg { dst, src },
            (UnOp::Not, ScalarType::Bool) => IrOp::BoolNot { dst, src },
            (UnOp::Pos, _) => IrOp::Copy { dst, src },
            _ => return None,
        };
        self.ops.push(op);
        Some(Val::Scalar(dst, ty))
    }

    fn binary(&mut self, op: BinOp, lhs: &Expr, rhs: &Expr) -> Option<Val> {
        let (a, at) = self.expr(lhs)?.scalar()?;
        let (b, bt) = self.expr(rhs)?.scalar()?;
        match op {
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Mod => {
                let iop = match op {
                    BinOp::Add => IntOp::Add,
                    BinOp::Sub => IntOp::Sub,
                    BinOp::Mul => IntOp::Mul,
                    _ => IntOp::Rem,
                };
                let fop = match op {
                    BinOp::Add => FloatOp::Add,
                    BinOp::Sub => FloatOp::Sub,
                    BinOp::Mul => FloatOp::Mul,
                    _ => FloatOp::Rem,
                };
                let ty = numeric_result(at, bt)?;
                let dst = self.alloc(Some(SlotType::Scalar(ty)));
                match ty {
                    ScalarType::I64 => self.ops.push(IrOp::IntBin { dst, a, b, op: iop }),
                    ScalarType::F64 => {
                        let (a, _) = self.coerce((a, at), ScalarType::F64)?;
                        let (b, _) = self.coerce((b, bt), ScalarType::F64)?;
                        self.ops.push(IrOp::FloatBin { dst, a, b, op: fop });
                    }
                    ScalarType::Bool => return None,
                }
                Some(Val::Scalar(dst, ty))
            }
            BinOp::Div => {
                // Only float division is representable (exact integer division yields a Rational).
                let ty = numeric_result(at, bt)?;
                if ty != ScalarType::F64 {
                    return None;
                }
                let (a, _) = self.coerce((a, at), ScalarType::F64)?;
                let (b, _) = self.coerce((b, bt), ScalarType::F64)?;
                let dst = self.alloc(Some(SlotType::Scalar(ScalarType::F64)));
                self.ops.push(IrOp::FloatBin {
                    dst,
                    a,
                    b,
                    op: FloatOp::Div,
                });
                Some(Val::Scalar(dst, ScalarType::F64))
            }
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                let cop = match op {
                    BinOp::Eq => CmpOp::Eq,
                    BinOp::Ne => CmpOp::Ne,
                    BinOp::Lt => CmpOp::Lt,
                    BinOp::Le => CmpOp::Le,
                    BinOp::Gt => CmpOp::Gt,
                    _ => CmpOp::Ge,
                };
                let ty = numeric_result(at, bt)?;
                let dst = self.alloc(Some(SlotType::Scalar(ScalarType::Bool)));
                match ty {
                    ScalarType::I64 => {
                        let (a, _) = self.coerce((a, at), ScalarType::I64)?;
                        let (b, _) = self.coerce((b, bt), ScalarType::I64)?;
                        self.ops.push(IrOp::IntCmp { dst, a, b, op: cop });
                    }
                    ScalarType::F64 => {
                        let (a, _) = self.coerce((a, at), ScalarType::F64)?;
                        let (b, _) = self.coerce((b, bt), ScalarType::F64)?;
                        self.ops.push(IrOp::FloatCmp { dst, a, b, op: cop });
                    }
                    ScalarType::Bool => return None,
                }
                Some(Val::Scalar(dst, ScalarType::Bool))
            }
            _ => None,
        }
    }

    fn call(&mut self, callee: &Expr, args: &[Expr]) -> Option<Val> {
        let ExprKind::Path { segments } = &callee.kind else {
            return None;
        };
        if segments.len() != 1 || segments[0].value != "to_f64" || args.len() != 1 {
            return None;
        }
        let (src, ty) = self.expr(&args[0])?.scalar()?;
        match ty {
            ScalarType::F64 => Some(Val::Scalar(src, ScalarType::F64)),
            ScalarType::I64 => {
                let dst = self.alloc(Some(SlotType::Scalar(ScalarType::F64)));
                self.ops.push(IrOp::I64ToF64 { dst, src });
                Some(Val::Scalar(dst, ScalarType::F64))
            }
            ScalarType::Bool => None,
        }
    }

    /// Emit a binary op into `dst`, coercing integer operands to `ty` when it is `F64`.
    pub(super) fn emit_bin_into(
        &mut self,
        dst: u16,
        a: u16,
        b: u16,
        ty: ScalarType,
        iop: IntOp,
        fop: FloatOp,
    ) {
        match ty {
            ScalarType::I64 => self.ops.push(IrOp::IntBin { dst, a, b, op: iop }),
            ScalarType::F64 => {
                // Operands are already F64 when `ty` is F64 (the caller coerced them).
                self.ops.push(IrOp::FloatBin { dst, a, b, op: fop });
            }
            ScalarType::Bool => unreachable!("bool arithmetic is rejected"),
        }
    }

    /// Coerce `(slot, from)` to `to`, emitting an `I64ToF64` when needed.
    pub(super) fn coerce(
        &mut self,
        v: (u16, ScalarType),
        to: ScalarType,
    ) -> Option<(u16, ScalarType)> {
        let (slot, from) = v;
        if from == to {
            return Some((slot, to));
        }
        match (from, to) {
            (ScalarType::I64, ScalarType::F64) => {
                let dst = self.alloc(Some(SlotType::Scalar(ScalarType::F64)));
                self.ops.push(IrOp::I64ToF64 { dst, src: slot });
                Some((dst, ScalarType::F64))
            }
            _ => None,
        }
    }
}
