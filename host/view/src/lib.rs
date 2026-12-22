//! The solver's view of the product, as plain types: what an emission is (`identity`), which the trusted zone's
//! record store keys every record by, the rows its feed carries to the browser's chrome (`surface`), and a request
//! body's structure (`body`).

pub mod assumptions;
pub mod body;
pub mod identity;
pub mod surface;
