//! SQL for the two-factor columns of users, recovery_codes and sign_in_challenges.

use crate::platform::sql::Connection;

use crate::platform::db::{query_all, query_i64};

/// (confirmed secret, pending secret, last used step) of a user.
pub fn secrets(
    c: &Connection,
    user_id: i64,
) -> anyhow::Result<Option<(Option<String>, Option<String>, Option<i64>)>> {
    Ok(query_all(
        c,
        "SELECT totp_secret, totp_pending, totp_step FROM users WHERE id = ?1",
        [user_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?
    .into_iter()
    .next())
}

pub fn set_pending(
    c: &Connection,
    user_id: i64,
    secret: &str,
    expires_at: i64,
) -> anyhow::Result<()> {
    c.execute(
        "UPDATE users SET totp_pending = ?2, totp_pending_expires_at = ?3 WHERE id = ?1",
        (user_id, secret, expires_at),
    )?;
    Ok(())
}

/// The waiting secret, unless it expired.
pub fn pending(c: &Connection, user_id: i64, now: i64) -> anyhow::Result<Option<String>> {
    Ok(query_all(
        c,
        "SELECT totp_pending FROM users WHERE id = ?1 AND totp_pending_expires_at > ?2",
        (user_id, now),
        |r| r.get::<Option<String>>(0),
    )?
    .into_iter()
    .next()
    .flatten())
}

/// The pending secret becomes the secret; `code_hashes` replace any older recovery codes.
pub fn enable(
    c: &Connection,
    user_id: i64,
    step: i64,
    code_hashes: &[String],
) -> anyhow::Result<()> {
    c.execute(
        "UPDATE users SET totp_secret = totp_pending, totp_pending = NULL, totp_pending_expires_at = NULL, totp_step = ?2 WHERE id = ?1",
        (user_id, step),
    )
    ?;
    c.execute("DELETE FROM recovery_codes WHERE user_id = ?1", [user_id])?;
    for h in code_hashes {
        c.execute(
            "INSERT INTO recovery_codes (user_id, code_hash) VALUES (?1, ?2)",
            (user_id, h.as_str()),
        )?;
    }
    Ok(())
}

pub fn set_step(c: &Connection, user_id: i64, step: i64) -> anyhow::Result<()> {
    c.execute(
        "UPDATE users SET totp_step = ?2 WHERE id = ?1",
        (user_id, step),
    )?;
    Ok(())
}

/// Uses an unused recovery code of the user; false when none matches.
pub fn use_recovery(
    c: &Connection,
    user_id: i64,
    code_hash: &str,
    at: i64,
) -> anyhow::Result<bool> {
    let n = c
        .execute(
            "UPDATE recovery_codes SET used_at = ?3 WHERE user_id = ?1 AND code_hash = ?2 AND used_at IS NULL",
            (user_id, code_hash, at),
        )
        ?;
    Ok(n == 1)
}

pub fn codes_left(c: &Connection, user_id: i64) -> anyhow::Result<i64> {
    Ok(query_i64(
        c,
        "SELECT count(*) FROM recovery_codes WHERE user_id = ?1 AND used_at IS NULL",
        [user_id],
    )?
    .unwrap_or(0))
}

/// Two-factor off: no secret, no pending secret, no codes, no open challenge.
pub fn clear(c: &Connection, user_id: i64) -> anyhow::Result<()> {
    c.execute(
        "UPDATE users SET totp_secret = NULL, totp_pending = NULL, totp_pending_expires_at = NULL, totp_step = NULL WHERE id = ?1",
        [user_id],
    )
    ?;
    c.execute("DELETE FROM recovery_codes WHERE user_id = ?1", [user_id])?;
    c.execute(
        "DELETE FROM sign_in_challenges WHERE user_id = ?1",
        [user_id],
    )?;
    Ok(())
}

pub fn insert_challenge(
    c: &Connection,
    token_hash: &str,
    user_id: i64,
    expires_at: i64,
) -> anyhow::Result<()> {
    c.execute(
        "INSERT INTO sign_in_challenges (token_hash, user_id, expires_at) VALUES (?1, ?2, ?3)",
        (token_hash, user_id, expires_at),
    )?;
    Ok(())
}

/// (user_id, wrong attempts) of a live challenge whose user is not disabled.
pub fn find_challenge(
    c: &Connection,
    token_hash: &str,
    at: i64,
) -> anyhow::Result<Option<(i64, i64)>> {
    Ok(query_all(
        c,
        "SELECT ch.user_id, ch.attempts FROM sign_in_challenges ch JOIN users u ON u.id = ch.user_id
         WHERE ch.token_hash = ?1 AND ch.expires_at > ?2 AND u.disabled_at IS NULL",
        (token_hash, at),
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    ?
    .into_iter()
    .next())
}

pub fn count_attempt(c: &Connection, token_hash: &str) -> anyhow::Result<()> {
    c.execute(
        "UPDATE sign_in_challenges SET attempts = attempts + 1 WHERE token_hash = ?1",
        [token_hash],
    )?;
    Ok(())
}

pub fn delete_challenge(c: &Connection, token_hash: &str) -> anyhow::Result<()> {
    c.execute(
        "DELETE FROM sign_in_challenges WHERE token_hash = ?1",
        [token_hash],
    )?;
    Ok(())
}

/// Up to `limit` expired challenges; returns how many it deleted.
/// Expired sign-in challenges, and waiting secrets nobody confirmed in time; up to `limit` of each.
pub fn purge(c: &Connection, now: i64, limit: i64) -> anyhow::Result<u64> {
    let challenges = c
        .execute(
            "DELETE FROM sign_in_challenges WHERE rowid IN (SELECT rowid FROM sign_in_challenges WHERE expires_at < ?1 LIMIT ?2)",
            (now, limit),
        )
        ?;
    let pending = c.execute(
        "UPDATE users SET totp_pending = NULL, totp_pending_expires_at = NULL
             WHERE id IN (SELECT id FROM users WHERE totp_pending_expires_at <= ?1 LIMIT ?2)",
        (now, limit),
    )?;
    Ok(challenges + pending)
}
