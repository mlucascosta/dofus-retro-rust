//! Importer of the server's own data: reads a MySQL dump and writes the lab's data tables (see spec 46, section 6).

pub mod gathering;
pub mod scripts;
pub mod spells;
pub mod sql;
pub mod store;
