//! Lectura de filas de SQL crudo.

use app_core::domain::error::ClickCareError;
use toasty::stmt::Value;

/// Columnas de una fila, en el orden del `select`.
pub struct Row(std::vec::IntoIter<Value>);

fn invalid(detail: impl std::fmt::Display) -> ClickCareError {
    ClickCareError::generic(format!("Columna con un tipo inesperado ({detail})"))
}

impl Row {
    pub fn new(row: Value) -> Self {
        Self(row.into_record().fields.into_iter())
    }

    /// Siguiente columna; `None` si es nula.
    pub fn optional<T>(&mut self) -> Result<Option<T>, ClickCareError>
    where
        T: TryFrom<Value>,
        T::Error: std::fmt::Display,
    {
        match self.0.next() {
            None => Err(invalid("falta una columna")),
            Some(Value::Null) => Ok(None),
            Some(value) => T::try_from(value).map(Some).map_err(invalid),
        }
    }

    /// Siguiente columna, que no admite nulos.
    pub fn required<T>(&mut self) -> Result<T, ClickCareError>
    where
        T: TryFrom<Value>,
        T::Error: std::fmt::Display,
    {
        self.optional()?.ok_or_else(|| invalid("nulo"))
    }
}
