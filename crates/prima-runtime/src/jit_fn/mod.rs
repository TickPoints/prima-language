//! Whole-function JIT lowering (spec §19.2): translate a pure numeric `fn` body into the typed
//! register IR consumed by `prima_jit::func::compile_ir`.
//!
//! Only the numeric subset is lowered: `I64`/`F64`/`Bool` locals and dense local arrays of those
//! element types, arithmetic/comparisons, `to_f64`, `if`/`while`/`for`/`return`, `local.push`,
//! `local.len()` and indexing. Anything else makes the lowering return `None`, and the caller
//! stays on the interpreter. Slot allocation and branch patching live in `lower`, the statement,
//! expression, and array lowering in `stmt`, `expr`, and `array`.

use std::collections::HashMap;

use prima_core::{Number, Real, Value};
use prima_jit::ir::{CmpOp, ElemType, FloatOp, IntOp, IrFunction, IrOp, ScalarType, SlotType};
use prima_syntax::ast::{
    AssignOp, BinOp, Block, Expr, ExprKind, IndexItem, Literal, Param, Pattern, Stmt, UnOp,
};

use crate::config::OptLevel;
use crate::eval::{Evaluator, JitFnCache};

mod array;
mod expr;
mod lower;
mod stmt;
#[cfg(test)]
mod tests;

use lower::Lowerer;

/// A lowered value: a scalar in a slot, or an array in a slot (element type may still be unknown
/// for a not-yet-populated `[]` literal).
#[derive(Clone, Copy)]
enum Val {
    Scalar(u16, ScalarType),
    Array(u16),
}

impl Val {
    fn slot(self) -> u16 {
        match self {
            Val::Scalar(s, _) | Val::Array(s) => s,
        }
    }

    fn scalar(self) -> Option<(u16, ScalarType)> {
        match self {
            Val::Scalar(s, t) => Some((s, t)),
            Val::Array(..) => None,
        }
    }
}

/// Lower a `fn` body, or `None` when it is outside the JIT subset.
pub(crate) fn lower_fn(params: &[Param], body: &Block) -> Option<IrFunction> {
    let mut lw = Lowerer {
        ops: Vec::new(),
        slot_types: Vec::new(),
        scopes: vec![HashMap::new()],
        returns: Vec::new(),
    };
    let mut param_types = Vec::with_capacity(params.len());
    for p in params {
        if p.is_self {
            return None;
        }
        let ty = param_scalar(p.type_ann.as_ref())?;
        let slot = lw.alloc(Some(SlotType::Scalar(ty)));
        lw.bind(&p.name.value, slot);
        param_types.push(ty);
    }
    lw.block(body, true)?;

    let ret = *lw.returns.first()?;
    if lw.returns.iter().any(|&t| t != ret) {
        return None;
    }
    let slots: Option<Vec<SlotType>> = lw.slot_types.iter().copied().collect();
    Some(IrFunction {
        ops: lw.ops,
        slots: slots?,
        params: param_types,
        ret,
    })
}

/// Map a parameter annotation to a JIT scalar type.
fn param_scalar(ty: Option<&prima_syntax::ast::Type>) -> Option<ScalarType> {
    use prima_syntax::ast::Type;
    match ty? {
        Type::Integer
        | Type::I8
        | Type::I16
        | Type::I32
        | Type::I64
        | Type::I128
        | Type::U8
        | Type::U16
        | Type::U32
        | Type::U64
        | Type::U128
        | Type::Isize
        | Type::Usize => Some(ScalarType::I64),
        Type::F64 | Type::F32 => Some(ScalarType::F64),
        Type::Bool => Some(ScalarType::Bool),
        _ => None,
    }
}

/// A literal value usable as an array-push immediate or constant.
#[derive(Clone, Copy)]
enum LitVal {
    I64(i64),
    F64(f64),
    Bool(bool),
}

/// A literal integer step, including a unary-minus literal (`step -1`).
fn int_constant(e: &Expr) -> Option<i64> {
    match &e.kind {
        ExprKind::Literal(Literal::Integer(s)) => s.parse::<i64>().ok(),
        ExprKind::Unary {
            op: UnOp::Neg,
            operand,
        } => int_constant(operand).map(|v| -v),
        _ => None,
    }
}

fn literal_value(e: &Expr) -> Option<LitVal> {
    match &e.kind {
        ExprKind::Literal(Literal::Integer(s)) => s.parse::<i64>().ok().map(LitVal::I64),
        ExprKind::Literal(Literal::Float(s)) => s.parse::<f64>().ok().map(LitVal::F64),
        ExprKind::Literal(Literal::Bool(b)) => Some(LitVal::Bool(*b)),
        ExprKind::Path { segments } if segments.len() == 1 => match segments[0].value.as_str() {
            "true" => Some(LitVal::Bool(true)),
            "false" => Some(LitVal::Bool(false)),
            _ => None,
        },
        _ => None,
    }
}

/// The common numeric type of two scalar operands, or `None` for non-numeric/bool operands.
fn numeric_result(a: ScalarType, b: ScalarType) -> Option<ScalarType> {
    match (a, b) {
        (ScalarType::I64, ScalarType::I64) => Some(ScalarType::I64),
        (ScalarType::F64, _) | (_, ScalarType::F64) => Some(ScalarType::F64),
        _ => None,
    }
}

fn elem_scalar(e: ElemType) -> ScalarType {
    match e {
        ElemType::I64 => ScalarType::I64,
        ElemType::F64 => ScalarType::F64,
        ElemType::Bool => ScalarType::Bool,
    }
}

fn slot_scalar_type(t: SlotType) -> Option<ScalarType> {
    match t {
        SlotType::Scalar(t) => Some(t),
        SlotType::Array(_) => None,
    }
}

/// Outcome of an attempted whole-function JIT call (spec §19.2). Callers use it to keep the
/// observable behavior and the path counters in sync: only `Hit` means native code actually ran.
pub(crate) enum JitOutcome {
    Hit(Value),
    /// Compiled code ran but deoptimized (exact-arithmetic overflow / out-of-range index), so the
    /// caller re-runs the call on the interpreter.
    Deopt,
    /// The JIT declined before running: disabled by `opt_level`, body outside the numeric subset,
    /// arity mismatch, or an argument that is not a faithful scalar.
    Ineligible,
}

impl Evaluator {
    /// Try to run a host `fn` through the whole-function JIT (spec §19.2). Returns `Ineligible` when
    /// the JIT is disabled, the body is outside the numeric subset, or an argument is incompatible;
    /// `Deopt` when the compiled code deoptimized (the caller then uses the VM/AST path). The JIT is
    /// pure, so a deopt re-run cannot duplicate side effects.
    pub(crate) fn try_jit_call(
        &mut self,
        params: &[Param],
        body: &Block,
        cache: &JitFnCache,
        args: &[Value],
    ) -> JitOutcome {
        if self.current_config().opt_level < OptLevel::O2 || args.len() != params.len() {
            self.path_stats.jit_ineligible += 1;
            return JitOutcome::Ineligible;
        }
        let compiled =
            cache.get_or_init(|| lower_fn(params, body).and_then(|ir| prima_jit::compile_ir(&ir)));
        let Some(compiled) = compiled.as_ref() else {
            self.path_stats.jit_ineligible += 1;
            return JitOutcome::Ineligible;
        };
        let mut words = Vec::with_capacity(args.len());
        for (v, ty) in args.iter().zip(&compiled.params) {
            let Some(word) = value_to_jit_word(v, *ty) else {
                self.path_stats.jit_ineligible += 1;
                return JitOutcome::Ineligible;
            };
            words.push(word);
        }
        let mut ctx = prima_jit::JitContext::default();
        let raw = compiled.call_raw(&mut ctx, &words);
        if ctx.error != 0 {
            self.path_stats.jit_deopts += 1;
            return JitOutcome::Deopt;
        }
        self.path_stats.jit_hits += 1;
        JitOutcome::Hit(jit_word_to_value(raw, compiled.ret))
    }
}

/// Convert an argument `Value` to the raw word the JIT expects, or `None` when the value is not a
/// faithful representation of the parameter type (the caller then falls back to the interpreter).
fn value_to_jit_word(v: &Value, ty: ScalarType) -> Option<u64> {
    match (v, ty) {
        (Value::Number(n), ScalarType::I64) => match n {
            // Only exact integers map to the JIT's i64; a Rational/Real/etc. would change semantics.
            Number::Real(_) | Number::Rational(_) | Number::Complex(_) | Number::BigFloat(_) => {
                None
            }
            _ => n.as_i64().map(|x| x as u64),
        },
        (Value::Number(n), ScalarType::F64) if !n.is_complex() => Some(n.to_f64_lossy().to_bits()),
        (Value::Bool(b), ScalarType::Bool) => Some(u64::from(*b)),
        _ => None,
    }
}

/// Convert the JIT's raw result word back to a `Value`.
fn jit_word_to_value(word: u64, ty: ScalarType) -> Value {
    match ty {
        ScalarType::I64 => Value::Number(Number::from(word as i64)),
        ScalarType::F64 => Value::Number(Number::Real(Real::F64(f64::from_bits(word)))),
        ScalarType::Bool => Value::Bool(word != 0),
    }
}
