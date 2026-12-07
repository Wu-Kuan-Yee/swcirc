//! Abstract syntax tree of the design language.

use alloc::string::String;
use alloc::vec::Vec;

/// Boolean operations available in expressions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    /// Bitwise NOT.
    Not,
    /// AND of two or more arguments.
    And,
    /// OR of two or more arguments.
    Or,
    /// Inverted AND.
    Nand,
    /// Inverted OR.
    Nor,
    /// XOR (parity) of two or more arguments.
    Xor,
    /// Inverted XOR.
    Xnor,
    /// Two-to-one multiplexer: `mux(sel, a, b)` is `sel ? a : b`.
    Mux,
    /// Identity buffer.
    Buf,
    /// Exactly one of the arguments is one.
    OneHot,
    /// At most one of the arguments is one.
    OneHot0,
}

impl Op {
    /// Parse a function name. Returns `None` when the name is not an operator.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "not" => Some(Self::Not),
            "and" => Some(Self::And),
            "or" => Some(Self::Or),
            "nand" => Some(Self::Nand),
            "nor" => Some(Self::Nor),
            "xor" => Some(Self::Xor),
            "xnor" => Some(Self::Xnor),
            "mux" => Some(Self::Mux),
            "buf" => Some(Self::Buf),
            "onehot" => Some(Self::OneHot),
            "onehot0" => Some(Self::OneHot0),
            _ => None,
        }
    }

    /// Human-readable function name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Not => "not",
            Self::And => "and",
            Self::Or => "or",
            Self::Nand => "nand",
            Self::Nor => "nor",
            Self::Xor => "xor",
            Self::Xnor => "xnor",
            Self::Mux => "mux",
            Self::Buf => "buf",
            Self::OneHot => "onehot",
            Self::OneHot0 => "onehot0",
        }
    }

    /// Number of arguments this operation accepts, or a minimum arity for the
    /// variadic operations. `mux` is handled separately.
    #[must_use]
    pub fn arity(self) -> Arity {
        match self {
            Self::Not | Self::Buf => Arity::Exact(1),
            Self::Mux => Arity::Exact(3),
            Self::And | Self::Or | Self::Nand | Self::Nor | Self::Xor | Self::Xnor => {
                Arity::AtLeast(2)
            }
            Self::OneHot | Self::OneHot0 => Arity::AtLeast(1),
        }
    }
}

/// Arity constraint of an operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arity {
    /// Exactly this many arguments.
    Exact(usize),
    /// At least this many arguments.
    AtLeast(usize),
}

/// Trigger of a state update: an edge-triggered register or a level-sensitive
/// transparent latch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    /// Edge-triggered register updated at the rising clock edge.
    Rising,
    /// Edge-triggered register updated at the falling clock edge.
    Falling,
    /// Level-sensitive latch, transparent while the clock is high.
    High,
    /// Level-sensitive latch, transparent while the clock is low.
    Low,
}

impl Edge {
    /// Parse the trigger identifier used inside `next<...>` or `latch<...>`.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "rising" => Some(Self::Rising),
            "falling" => Some(Self::Falling),
            "high" => Some(Self::High),
            "low" => Some(Self::Low),
            _ => None,
        }
    }

    /// Name used in reports (`rising`, `falling`, `high`, `low`).
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Rising => "rising",
            Self::Falling => "falling",
            Self::High => "high",
            Self::Low => "low",
        }
    }

    /// True for edge-triggered registers.
    #[must_use]
    pub fn is_edge_triggered(self) -> bool {
        matches!(self, Self::Rising | Self::Falling)
    }

    /// True for level-sensitive latches.
    #[must_use]
    pub fn is_level_sensitive(self) -> bool {
        matches!(self, Self::High | Self::Low)
    }
}

/// A Boolean expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    /// Literal zero or one.
    Const(bool),
    /// Reference to an input, state or local name.
    Var(String),
    /// Operator application.
    Call(Op, Vec<Expr>),
}

/// A top-level statement of a design description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Statement {
    /// `port: a, b, c;`
    Ports(Vec<String>),
    /// `clock: name;`
    Clock(String),
    /// `name = expression;`
    Assign { name: String, expr: Expr },
    /// `next<trigger>(name) = expression;` or `latch<phase>(name) = ...;`
    StateUpdate {
        trigger: Edge,
        name: String,
        expr: Expr,
    },
}

/// A parsed design description.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Program {
    /// Port names in declaration order, duplicates preserved for validation.
    pub ports: Vec<String>,
    /// Optional explicit clock name.
    pub clock: Option<String>,
    /// Assignment and state-update statements in source order.
    pub statements: Vec<Statement>,
    /// `assume:` constraints on the environment, in source order.
    pub assumes: Vec<Expr>,
    /// `assert:` properties the circuit must satisfy, in source order.
    pub asserts: Vec<Expr>,
}

impl core::fmt::Display for Expr {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Const(true) => formatter.write_str("1"),
            Self::Const(false) => formatter.write_str("0"),
            Self::Var(name) => formatter.write_str(name),
            Self::Call(op, args) => {
                formatter.write_str(op.name())?;
                formatter.write_str("(")?;
                for (index, arg) in args.iter().enumerate() {
                    if index > 0 {
                        formatter.write_str(", ")?;
                    }
                    write!(formatter, "{arg}")?;
                }
                formatter.write_str(")")
            }
        }
    }
}
