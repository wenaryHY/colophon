pub use colophon_core::modules::seo::*;
pub mod robots;
pub mod sitemap;
pub(crate) mod xml;
pub use sitemap::infer_site_url_from_host_header;
