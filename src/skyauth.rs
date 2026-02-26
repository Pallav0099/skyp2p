use std::sync::Arc;
use anyhow::Result;
use futures_lite::future::Boxed as BoxedFuture;
use iroh::endpoint::{Connecting, get_remote_node_id};
use iroh::protocol::ProtocolHandler;
use serde::{Serialize, Deserialize};
use crate::identity::{SkyDb, PeerEntry};
use crate::utils::now_ts;

pub const ALPN: &[u8] = b"unixlab/auth/0";

#[derive(Serialize, Deserialize, Debug)]
pub enum AuthRequest {
    Knock { sender_handle: String },
    Approve { sender_handle: String },
    Response { approved: bool },
}

#[derive(Debug, Clone)]
pub struct Skyauth {
    pub my_handle: String,
    pub db: Arc<SkyDb>,
}

impl ProtocolHandler for Skyauth {
    fn accept(self: Arc<Self>, conn: Connecting) -> BoxedFuture<Result<()>> {
        let db = self.db.clone();

        Box::pin(async move {
            let connection = conn.await?;
            let remote_key = get_remote_node_id(&connection)?;
            let remote_id = remote_key.to_string();

            let (mut send, mut recv) = connection.accept_bi().await?;
            let buf = recv.read_to_end(65536).await?;
            let req: AuthRequest = postcard::from_bytes(&buf)?;

            match req {
                AuthRequest::Knock { sender_handle } => {
                    // Auto-approve if already known & approved
                    if let Ok(Some(peer)) = db.get_peer_by_alias(&sender_handle) {
                        if peer.approved && peer.node_id == remote_id {
                            let resp = AuthRequest::Response { approved: true };
                            send.write_all(&postcard::to_stdvec(&resp)?).await?;
                            send.finish()?;
                            let _ = db.save_request_event("reconnect", &sender_handle, &remote_id);
                            return Ok(());
                        }
                    }

                    // New knock → save to pending
                    db.add_pending_request(&sender_handle, &remote_id)?;
                    let _ = db.save_request_event("received", &sender_handle, &remote_id);
                }

                AuthRequest::Approve { sender_handle } => {
                    // B approved us and is connecting back.
                    // Save B as peer, send confirmation response.
                    db.save_peer(PeerEntry {
                        alias: sender_handle.clone(),
                        node_id: remote_id.clone(),
                        approved: true,
                        last_seen: now_ts(),
                    })?;
                    // Remove from sent requests (we sent a knock earlier)
                    let _ = db.remove_sent_request(&sender_handle);
                    let _ = db.save_request_event("approved", &sender_handle, &remote_id);

                    let resp = AuthRequest::Response { approved: true };
                    send.write_all(&postcard::to_stdvec(&resp)?).await?;
                    send.finish()?;
                }

                AuthRequest::Response { .. } => {
                    // We don't expect to receive Response on the accept side
                }
            }

            Ok(())
        })
    }
}