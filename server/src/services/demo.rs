//! Demo mode (`KUBUNO_DEMO_MODE=1`, set by the core on a public demo instance).
//!
//! In the demo a form can never call a third party: the "callback URL"
//! (webhook) setting is refused when saved and never fired. Every user gets one
//! fictional sample form with fake responses the first time the list is read,
//! so the analytics screens are not empty.

use serde_json::{json, Value};
use uuid::Uuid;

use kubuno_db::{params, DbPool};

use crate::services::repo;

/// Message shown by every refusal.
pub const DEMO_DISABLED_MESSAGE: &str = "Disabled in the demo";

/// `true` when `settings` (a form's settings JSON) configures a webhook.
pub fn has_webhook(settings: &Value) -> bool {
    settings
        .get("webhookUrl")
        .and_then(|v| v.as_str())
        .is_some_and(|u| !u.trim().is_empty())
}

/// Deterministic id of a user's sample form: concurrent first reads collide on
/// the primary key, so only one of them seeds.
fn sample_form_id(owner: Uuid) -> Uuid {
    let mut b = *owner.as_bytes();
    for (i, x) in b.iter_mut().enumerate() {
        *x ^= 0xA5u8.wrapping_add(i as u8);
    }
    Uuid::from_bytes(b)
}

/// One sample question: type, title, required, options.
fn sample_questions() -> Vec<(&'static str, &'static str, bool, Value)> {
    vec![
        ("short_text", "Quel est votre prénom ?", true, json!({})),
        (
            "multiple_choice",
            "Comment avez-vous découvert Kubuno ?",
            true,
            json!({ "options": [
                { "id": "friend", "label": "Un ami" },
                { "id": "web",    "label": "Un site web" },
                { "id": "event",  "label": "Un événement" },
            ]}),
        ),
        ("long_text", "Quelle fonctionnalité aimeriez-vous voir ?", false, json!({})),
    ]
}

/// Sample respondents: (name, e-mail, source option, comment).
const RESPONDENTS: &[(&str, &str, &str, &str)] = &[
    ("Alice Martin", "alice@example.com", "friend", "Un mode sombre pour les formulaires."),
    ("Bruno Costa", "bruno@example.org", "web", "Des modèles de sondage prêts à l'emploi."),
    ("Chloé Durand", "chloe@example.com", "event", "Export vers un tableur."),
    ("David Moreau", "david@example.org", "web", "Plus de types de questions."),
    ("Emma Petit", "emma@example.com", "friend", ""),
];

/// Creates the sample form (with questions and fake responses) for `owner` if
/// the user has no form at all. Idempotent and safe under concurrent calls.
pub async fn ensure_sample_form(db: &DbPool, owner: Uuid) -> Result<(), sqlx::Error> {
    let total: i64 = db
        .fetch_scalar(
            &format!("SELECT {} FROM forms.forms WHERE owner_id = $1", db.backend().count_bigint("*")),
            params![owner],
        )
        .await?;
    if total > 0 {
        return Ok(());
    }

    let form_id = sample_form_id(owner);
    // A concurrent first read inserted it already: nothing left to do.
    if db
        .execute(
            "INSERT INTO forms.forms (id, owner_id, title, description) VALUES ($1, $2, $3, $4)",
            params![
                form_id,
                owner,
                "Exemple : enquête de satisfaction",
                "Formulaire fictif créé pour la démo."
            ],
        )
        .await
        .is_err()
    {
        return Ok(());
    }

    let mut question_ids = Vec::new();
    for (pos, (qtype, title, required, options)) in sample_questions().into_iter().enumerate() {
        let q = repo::create_question(db, form_id, pos as i32, false, qtype, title).await?;
        repo::update_question(
            db,
            q.id,
            qtype,
            title,
            None,
            required,
            &options,
            0,
            &json!([]),
            None,
            None,
        )
        .await?;
        question_ids.push(q.id);
    }

    for (i, (name, email, source, comment)) in RESPONDENTS.iter().enumerate() {
        let ip = format!("203.0.113.{}", 10 + i);
        let resp = repo::insert_response(
            db,
            form_id,
            None,
            Some(email),
            Some(name),
            &ip,
            Some(30 + 7 * i as i32),
            None,
            None,
        )
        .await?;
        let first = name.split(' ').next().unwrap_or(name);
        repo::insert_answer(db, resp.id, question_ids[0], &json!(first), None, 0).await?;
        repo::insert_answer(db, resp.id, question_ids[1], &json!(source), None, 0).await?;
        if !comment.is_empty() {
            repo::insert_answer(db, resp.id, question_ids[2], &json!(comment), None, 0).await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_webhook() {
        assert!(has_webhook(&json!({ "webhookUrl": "https://example.com/h" })));
        assert!(!has_webhook(&json!({ "webhookUrl": "  " })));
        assert!(!has_webhook(&json!({ "webhookUrl": null })));
        assert!(!has_webhook(&json!({})));
    }

    #[test]
    fn sample_id_is_stable_and_distinct() {
        let a = Uuid::new_v4();
        assert_eq!(sample_form_id(a), sample_form_id(a));
        assert_ne!(sample_form_id(a), a);
    }
}
