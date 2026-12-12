//! Slot allocation, scopes, and instruction emission for the whole-function JIT lowerer
//! (spec §19.2). The statement, expression, and array lowering that drives these primitives lives
//! in `stmt`, `expr`, and `array`.

use super::*;

pub(super) struct Lowerer {
    pub(super) ops: Vec<IrOp>,
    pub(super) slot_types: Vec<Option<SlotType>>,
    pub(super) scopes: Vec<HashMap<String, u16>>,
    pub(super) returns: Vec<ScalarType>,
}

impl Lowerer {
    pub(super) fn alloc(&mut self, ty: Option<SlotType>) -> u16 {
        let slot = self.slot_types.len() as u16;
        self.slot_types.push(ty);
        slot
    }

    pub(super) fn set_type(&mut self, slot: u16, ty: SlotType) {
        self.slot_types[slot as usize] = Some(ty);
    }

    /// Materialize an `i64` constant in a fresh slot (operands such as omitted slice bounds).
    pub(super) fn i64_const(&mut self, v: i64) -> u16 {
        let dst = self.alloc(Some(SlotType::Scalar(ScalarType::I64)));
        self.ops.push(IrOp::ConstI64 { dst, v });
        dst
    }

    pub(super) fn bind(&mut self, name: &str, slot: u16) {
        self.scopes
            .last_mut()
            .expect("scope")
            .insert(name.to_string(), slot);
    }

    pub(super) fn lookup(&self, name: &str) -> Option<u16> {
        self.scopes.iter().rev().find_map(|s| s.get(name).copied())
    }

    pub(super) fn var_type(&self, slot: u16) -> Option<SlotType> {
        self.slot_types[slot as usize]
    }

    pub(super) fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    pub(super) fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    pub(super) fn emit(&mut self, op: IrOp) -> u16 {
        let dst = match &op {
            IrOp::ConstI64 { dst, .. }
            | IrOp::ConstF64 { dst, .. }
            | IrOp::ConstBool { dst, .. }
            | IrOp::Copy { dst, .. }
            | IrOp::IntBin { dst, .. }
            | IrOp::IntBinImm { dst, .. }
            | IrOp::FloatBin { dst, .. }
            | IrOp::FloatBinImm { dst, .. }
            | IrOp::IntNeg { dst, .. }
            | IrOp::FloatNeg { dst, .. }
            | IrOp::I64ToF64 { dst, .. }
            | IrOp::IntCmp { dst, .. }
            | IrOp::FloatCmp { dst, .. }
            | IrOp::BoolNot { dst, .. }
            | IrOp::NewArray { dst, .. }
            | IrOp::ArrayCopy { dst, .. }
            | IrOp::ArrayLen { dst, .. }
            | IrOp::ArrayGet { dst, .. } => *dst,
            _ => 0,
        };
        self.ops.push(op);
        dst
    }

    pub(super) fn branch(&mut self, cond: u16, negate: bool) -> usize {
        let at = self.ops.len();
        self.ops.push(IrOp::BranchBool {
            cond,
            negate,
            target: 0,
        });
        at
    }

    pub(super) fn jump(&mut self) -> usize {
        let at = self.ops.len();
        self.ops.push(IrOp::Jump { target: 0 });
        at
    }

    pub(super) fn patch(&mut self, at: usize, target: usize) {
        match &mut self.ops[at] {
            IrOp::BranchBool { target: t, .. } => *t = target as u32,
            IrOp::Jump { target: t } => *t = target as u32,
            _ => unreachable!("patch target is a branch/jump"),
        }
    }

    pub(super) fn ret_here(&mut self, v: Val) -> Option<()> {
        let (slot, ty) = v.scalar()?;
        self.returns.push(ty);
        self.ops.push(IrOp::Return { src: slot });
        Some(())
    }
}
