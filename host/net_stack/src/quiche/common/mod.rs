//! quiche/common: what quiche's protocols share.

pub mod http;
pub mod quiche_data_reader;
pub mod quiche_data_writer;
pub mod quiche_endian;
pub mod quiche_ip_address;
pub mod quiche_ip_address_family;
pub mod quiche_random;
pub mod quiche_socket_address;
pub mod structured_headers;

#[cfg(test)]
mod quiche_data_reader_test;
#[cfg(test)]
mod quiche_data_writer_test;
#[cfg(test)]
mod quiche_endian_test;
#[cfg(test)]
mod quiche_ip_address_test;
#[cfg(test)]
mod quiche_random_test;
#[cfg(test)]
mod quiche_socket_address_test;
#[cfg(test)]
mod structured_headers_test;
