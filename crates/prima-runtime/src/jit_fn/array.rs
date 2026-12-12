//! Array lowering for the whole-function JIT (spec §19.2): array literals, `local.push`, and
//! element-type resolution for dense local arrays.

use super::*;

impl Lowerer {
    /// Lower an array-valued expression (a variable bound to an array or an array literal).
    pub(super) fn array_of(&mut self, e: &Expr) -> Option<(u16, Option<ElemType>)> {
        match &e.kind {
            ExprKind::Path { segments } if segments.len() == 1 => {
                let slot = self.lookup(&segments[0].value)?;
                match self.slot_types[slot as usize] {
                    Some(SlotType::Array(et)) => Some((slot, Some(et))),
                    Some(SlotType::Scalar(_)) => None,
                    // An unresolved `[]` literal: the element type is set by the first push/fill.
                    None => Some((slot, None)),
                }
            }
            ExprKind::Array(items) => self.array_literal(items),
            _ => None,
        }
    }

    pub(super) fn array_literal(&mut self, items: &[Expr]) -> Option<(u16, Option<ElemType>)> {
        let slot = self.alloc(None);
        self.emit(IrOp::NewArray {
            dst: slot,
            elem: ElemType::F64,
        });
        for it in items {
            self.push_into((slot, None), it)?;
        }
        let et = match self.slot_types[slot as usize] {
            Some(SlotType::Array(et)) => Some(et),
            _ => None,
        };
        Some((slot, et))
    }

    /// Push `arg` onto array `arr`, resolving the array's element type on first use.
    pub(super) fn push_into(&mut self, arr: (u16, Option<ElemType>), arg: &Expr) -> Option<()> {
        let (slot, known) = arr;
        // Immediate forms for literal arguments.
        if let Some(v) = literal_value(arg) {
            match v {
                LitVal::I64(x) => {
                    let et = self.resolve_elem(slot, known, ElemType::I64)?;
                    debug_assert_eq!(et, ElemType::I64);
                    self.ops.push(IrOp::ArrayPushI64Imm { arr: slot, v: x });
                    return Some(());
                }
                LitVal::F64(x) => {
                    let et = self.resolve_elem(slot, known, ElemType::F64)?;
                    debug_assert_eq!(et, ElemType::F64);
                    self.ops.push(IrOp::ArrayPushF64Imm { arr: slot, v: x });
                    return Some(());
                }
                LitVal::Bool(x) => {
                    let et = self.resolve_elem(slot, known, ElemType::Bool)?;
                    debug_assert_eq!(et, ElemType::Bool);
                    self.ops.push(IrOp::ArrayPushBoolImm { arr: slot, v: x });
                    return Some(());
                }
            }
        }
        let (src, sty) = self.expr(arg)?.scalar()?;
        let et = match sty {
            ScalarType::I64 => ElemType::I64,
            ScalarType::F64 => ElemType::F64,
            ScalarType::Bool => ElemType::Bool,
        };
        self.resolve_elem(slot, known, et)?;
        self.ops.push(IrOp::ArrayPush { arr: slot, src });
        Some(())
    }

    fn resolve_elem(
        &mut self,
        slot: u16,
        known: Option<ElemType>,
        elem: ElemType,
    ) -> Option<ElemType> {
        match known {
            Some(e) if e != elem => None,
            Some(e) => Some(e),
            None => {
                self.set_type(slot, SlotType::Array(elem));
                Some(elem)
            }
        }
    }
}
