//! Preferences capability: each user's theme and single-key-shortcut switch in `public.user_preferences`.

use armoury_httpapi::{
    apis::preferences::{GetMyPreferencesResponse, Preferences, UpdateMyPreferencesResponse},
    models::{self, Theme},
};
use async_trait::async_trait;
use axum_extra::extract::CookieJar;
use headers::Host;
use http::Method;
use sqlx::PgPool;

use crate::{auth::Claims, httpapi::Api};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("preferences store: {0}")]
    Sql(#[from] sqlx::Error),
    #[error("a stored theme {0:?} is not in the contract")]
    UnknownTheme(String),
}

/// What a user who never saved preferences gets (UX-DR4: Light, shortcuts on).
fn defaults() -> models::Preferences {
    models::Preferences::new(Theme::Light, true)
}

/// The per-user preferences rows; `main.rs` builds it with the shared pool.
#[derive(Clone, Debug)]
pub struct Store {
    pool: PgPool,
}

impl Store {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// The user's saved preferences, or the defaults when there is no row.
    pub async fn get(&self, user_id: &str) -> Result<models::Preferences, Error> {
        let row: Option<(String, bool)> = sqlx::query_as(
            "SELECT theme, single_key_shortcuts FROM public.user_preferences WHERE user_id = $1",
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;
        row.map_or_else(|| Ok(defaults()), from_row)
    }

    /// Replaces both fields of the user's row and gives what is stored.
    pub async fn put(
        &self,
        user_id: &str,
        preferences: &models::Preferences,
    ) -> Result<models::Preferences, Error> {
        let row: (String, bool) = sqlx::query_as(
            "INSERT INTO public.user_preferences (user_id, theme, single_key_shortcuts) \
             VALUES ($1, $2, $3) \
             ON CONFLICT (user_id) DO UPDATE SET theme = EXCLUDED.theme, \
             single_key_shortcuts = EXCLUDED.single_key_shortcuts, updated_at = now() \
             RETURNING theme, single_key_shortcuts",
        )
        .bind(user_id)
        .bind(preferences.theme.to_string())
        .bind(preferences.single_key_shortcuts)
        .fetch_one(&self.pool)
        .await?;
        from_row(row)
    }
}

fn from_row((theme, single_key_shortcuts): (String, bool)) -> Result<models::Preferences, Error> {
    let theme = theme.parse().map_err(|_| Error::UnknownTheme(theme))?;
    Ok(models::Preferences::new(theme, single_key_shortcuts))
}

#[async_trait]
impl Preferences for Api {
    type Claims = Claims;

    async fn get_my_preferences(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
    ) -> Result<GetMyPreferencesResponse, ()> {
        match self.preferences.get(&claims.user_id).await {
            Ok(preferences) => Ok(GetMyPreferencesResponse::Status200_ThePreferences(
                preferences,
            )),
            Err(error) => {
                tracing::error!(%error, user_id = claims.user_id, "reading preferences failed");
                Err(())
            }
        }
    }

    async fn update_my_preferences(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        claims: &Claims,
        body: &models::Preferences,
    ) -> Result<UpdateMyPreferencesResponse, ()> {
        match self.preferences.put(&claims.user_id, body).await {
            Ok(stored) => Ok(UpdateMyPreferencesResponse::Status200_TheStoredPreferences(
                stored,
            )),
            Err(error) => {
                tracing::error!(%error, user_id = claims.user_id, "saving preferences failed");
                Err(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stored_row_maps_to_the_contract_and_an_unknown_theme_is_an_error() {
        let dark = from_row(("dark".to_owned(), false)).unwrap();
        assert_eq!(dark, models::Preferences::new(Theme::Dark, false));
        assert!(from_row(("sepia".to_owned(), true)).is_err());
        assert_eq!(defaults(), models::Preferences::new(Theme::Light, true));
    }
}
