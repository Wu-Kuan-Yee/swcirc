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

/// Edge or level trigger of a state update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    /// Rising clock edge.
    Up,
    /// Falling clock edge.
    Down,
    /// Transparent while the clock is high.
    UpFlat,
    /// Transparent while the clock is low.
    DownFlat,
}

impl Edge {
    /// Parse the identifier used inside `next<...>`.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "up" => Some(Self::Up),
            "down" => Some(Self::Down),
            "up_flat" => Some(Self::UpFlat),
            "down_flat" => Some(Self::DownFlat),
            _ => None,
        }
    }

    /// Name used in reports (`up`, `down`, `up_flat`, `down_flat`).
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
            Self::UpFlat => "up_flat",
            Self::DownFlat => "down_flat",
        }
    }

    /// True for edge-triggered registers.
    #[must_use]
    pub fn is_edge_triggered(self) -> bool {
        matches!(self, Self::Up | Self::Down)
    }

    /// True for level-sensitive latches.
    #[must_use]
    pub fn is_level_sensitive(self) -> bool {
        matches!(self, Self::UpFlat | Self::DownFlat)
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
    /// `next<edge>(name) = expression;`
    Next {
        edge: Edge,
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
    /// Assignment and next-state statements in source order.
    pub statements: Vec<Statement>,
}
