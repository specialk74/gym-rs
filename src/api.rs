//! Server functions: called from the browser, executed on the server.

use leptos::prelude::*;
use leptos::server_fn::codec::Json;

use crate::model::{Data, Plan, Session};

/// Everybody's names; routine and sessions of `profile` (0: none chosen yet).
#[server(input = Json)]
pub async fn get_data(profile: i64) -> Result<Data, ServerFnError> {
    Ok(crate::db::with(|conn| crate::db::load(conn, profile))?)
}

/// Adds a person starting from a routine of `model::TEMPLATES`; returns their id.
#[server(input = Json)]
pub async fn create_profile(name: String, template: String) -> Result<i64, ServerFnError> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err(ServerFnError::new("Scrivi un nome."));
    }
    crate::db::with(|conn| crate::db::create_profile(conn, &name, &template))?
        .ok_or_else(|| ServerFnError::new(format!("C'è già qualcuno che si chiama {name}.")))
}

/// Saves a finished session; sending it again replaces it (a rating changed later).
#[server(input = Json)]
pub async fn save_session(session: Session) -> Result<(), ServerFnError> {
    Ok(crate::db::with(|conn| crate::db::save_session(conn, &session))?)
}

#[server(input = Json)]
pub async fn delete_session(id: String) -> Result<(), ServerFnError> {
    Ok(crate::db::with(|conn| crate::db::delete_session(conn, &id))?)
}

/// Saves the routine of `profile` (and the plates, shared by everybody).
#[server(input = Json)]
pub async fn save_plan(profile: i64, plan: Plan) -> Result<(), ServerFnError> {
    Ok(crate::db::with(|conn| crate::db::save_plan(conn, profile, &plan))?)
}
