use crate::config::constants::*;
use crate::net::connection::GameConnection;
use crate::proto::emailpb;

use anyhow::Result;

/// Check and claim all email rewards
pub async fn check_and_claim_emails(conn: &GameConnection) -> Result<()> {
    // Check both mailbox types (1 and 2)
    for box_type in [1, 2] {
        let req = emailpb::GetEmailListRequest { box_type };
        let reply: emailpb::GetEmailListReply =
            conn.rpc(EMAIL_SERVICE, "GetEmailList", &req).await?;

        let claimable: Vec<&emailpb::EmailItem> = reply
            .emails
            .iter()
            .filter(|e| e.has_reward && !e.claimed)
            .collect();

        if claimable.is_empty() {
            continue;
        }

        // Try batch claim first
        if let Some(first) = claimable.first() {
            let batch_req = emailpb::BatchClaimEmailRequest {
                box_type,
                email_id: first.id.clone(),
            };
            match conn
                .rpc::<_, emailpb::BatchClaimEmailReply>(EMAIL_SERVICE, "BatchClaimEmail", &batch_req)
                .await
            {
                Ok(reply) => {
                    if !reply.items.is_empty() {
                        tracing::info!("批量领取邮件奖励 {} 项 (邮箱{})", reply.items.len(), box_type);
                    }
                    continue;
                }
                Err(_) => {
                    // Fallback to single claims
                }
            }
        }

        // Single claims fallback
        for email in &claimable {
            let req = emailpb::ClaimEmailRequest {
                box_type,
                email_id: email.id.clone(),
            };
            match conn
                .rpc::<_, emailpb::ClaimEmailReply>(EMAIL_SERVICE, "ClaimEmail", &req)
                .await
            {
                Ok(reply) => {
                    if !reply.items.is_empty() {
                        tracing::info!("领取邮件: {}", email.title);
                    }
                }
                Err(e) => {
                    tracing::debug!("领取邮件 {} 失败: {}", email.title, e);
                }
            }
        }
    }

    Ok(())
}
