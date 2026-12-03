//! The methods a path takes, as a reply refusing another method names them
//! in its `Allow` header.

/// A path that is read.
pub const GET: &str = "GET";
/// A path that is posted to.
pub const POST: &str = "POST";
/// A path that is put.
pub const PUT: &str = "PUT";
/// A path that is read and posted to.
pub const GET_POST: &str = "GET, POST";
