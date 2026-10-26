//! Scalars (ARCHITECTURE.md §4.1, ADR-0012): parameters, named, with their values, and
//! formulas, named, whose expressions (ADR-0027) refer to their operand scalars by name;
//! and the values a node's single numbers are, a number or a scalar node.

use crate::error::GraphError;
use crate::expr::{ExprError, Expression};
use crate::graph::NodeId;

/// The longest name a scalar may have, in bytes.
pub const MAX_NAME: usize = 64;
/// The most operands a formula may have: each it uses is a name, one of its expression's
/// tokens, so more could not all be used. It bounds the check that no two share a name,
/// which compares each pair (TESTING.md T10).
pub const MAX_OPERANDS: usize = crate::expr::MAX_TOKENS;

/// A single number a node holds: written out, or the value of a scalar node added before.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value {
    /// The number itself.
    Number(f64),
    /// The value of the scalar node.
    Scalar(NodeId),
}

impl From<f64> for Value {
    fn from(value: f64) -> Self {
        Self::Number(value)
    }
}

impl From<NodeId> for Value {
    fn from(id: NodeId) -> Self {
        Self::Scalar(id)
    }
}

impl Value {
    /// The scalar node it refers to, if any.
    #[must_use]
    pub const fn scalar(self) -> Option<NodeId> {
        match self {
            Self::Number(_) => None,
            Self::Scalar(id) => Some(id),
        }
    }
}

/// A design variable: a name and its value.
#[derive(Debug, Clone, PartialEq)]
pub struct Parameter {
    name: String,
    value: f64,
}

impl Parameter {
    /// The parameter `name` of `value`, not yet checked.
    #[must_use]
    pub fn new(name: &str, value: f64) -> Self {
        Self { name: name.to_owned(), value }
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its value.
    #[must_use]
    pub const fn value(&self) -> f64 {
        self.value
    }

    pub(crate) fn check(&self, node: NodeId) -> Result<(), GraphError> {
        check_name(node, &self.name)?;
        if self.value.is_finite() {
            Ok(())
        } else {
            Err(GraphError::InvalidParameter {
                node,
                parameter: "value",
                requirement: crate::error::Requirement::Finite,
            })
        }
    }
}

/// A named expression whose names are its operand scalars' names.
#[derive(Debug, Clone, PartialEq)]
pub struct Formula {
    name: String,
    expression: Expression,
    operands: Vec<NodeId>,
}

impl Formula {
    /// The formula `name` of `text`, its names those of the scalar nodes `operands`.
    ///
    /// # Errors
    ///
    /// The [`ExprError`] of reading `text`.
    pub fn new(name: &str, text: &str, operands: Vec<NodeId>) -> Result<Self, ExprError> {
        Ok(Self { name: name.to_owned(), expression: Expression::parse(text)?, operands })
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its expression.
    #[must_use]
    pub const fn expression(&self) -> &Expression {
        &self.expression
    }

    /// The scalar nodes its names refer to, in order.
    #[must_use]
    pub fn operands(&self) -> &[NodeId] {
        &self.operands
    }

    pub(crate) const fn check(&self, node: NodeId) -> Result<(), GraphError> {
        let count = self.operands.len();
        if count > MAX_OPERANDS {
            return Err(GraphError::TooManyOperands { node, count, most: MAX_OPERANDS });
        }
        Ok(())
    }

    /// Its value, given each operand's name and value: every name the expression uses must
    /// be one operand's, and no two operands may share a name.
    pub(crate) fn evaluate(
        &self,
        node: NodeId,
        operands: &[(&str, f64)],
    ) -> Result<f64, GraphError> {
        check_name(node, &self.name)?;
        for (k, (name, _)) in operands.iter().enumerate() {
            if operands.iter().skip(k + 1).any(|(other, _)| other == name) {
                return Err(GraphError::DuplicateName { node, name: (*name).to_owned() });
            }
        }
        let value = |name: &str| operands.iter().find(|(n, _)| *n == name).map(|(_, v)| *v);
        self.expression.evaluate(value).map_err(|error| GraphError::Expression { node, error })
    }
}

/// Refuses a name that is not a letter or `_` then letters, digits and `_`, at most
/// [`MAX_NAME`] bytes, or that is `pi` or a function's.
pub(crate) fn check_name(node: NodeId, name: &str) -> Result<(), GraphError> {
    let mut chars = name.chars();
    let first = chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
    let rest = chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
    let free = Expression::parse(name).is_ok_and(|e| e.names() == [name]);
    if first && rest && free && name.len() <= MAX_NAME {
        Ok(())
    } else {
        Err(GraphError::InvalidName { node, name: name.chars().take(MAX_NAME).collect() })
    }
}
