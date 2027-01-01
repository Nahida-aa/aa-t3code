//! 连接运行时：WebSocket 传输（`transport`）、模型（`model`）、目录（`catalog`）、
//! 路线（`routes`）、连接呈现（`presentation`）与 PR routing 权限
//! （`pull_request_routing`），对应 t3code `packages/client-runtime/src/connection/`。

pub(crate) mod bounded_snapshot;
pub mod catalog;
pub(crate) mod deduped_bodies;
pub mod environment_pool;
pub(crate) mod id_table;
pub mod model;
pub mod presentation;
pub mod pull_request_routing;
pub mod registry;
pub mod routes;
pub mod session_permissions;
mod transport;

pub use transport::*;
