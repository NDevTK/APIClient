//! The solver's view of the product, as plain types: what an emission is (`identity`), which the trusted zone's
//! record store keys every record by, the rows its feed carries to the browser's chrome (`surface`), the steps of an attack (`attack`),
//! what an endpoint is and the requests the person's page sent to one (`endpoint`), a request body's structure (`body`), what a
//! value was read from (`unknown`), and what a path was asked on its way (`asked`).

pub mod asked;
pub mod attack;
pub mod body;
pub mod endpoint;
pub mod identity;
pub mod surface;
pub mod unknown;
