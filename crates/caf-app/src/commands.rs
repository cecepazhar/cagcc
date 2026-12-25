//! Thin Tauri command bindings for CAGCC.

use caf_core::{CafError, ai, backup, bitmyid, crash, env_hub, feedback, gcc, notes, prefs, profiles, vault};

async fn run_blocking<F, R>(f: F) -> Result<R, CafError>
where
    F: FnOnce() -> Result<R, CafError> + Send + 'static,
    R: Send + 'static,
{
    tokio::task::spawn_blocking(f).await.map_err(|e| {
        caf_core::CafError::Io(caf_core::error::IoError::Generic(format!(
            "Task join error: {e}"
        )))
    })?
}

// Window management commands
#[tauri::command]
pub async fn window_minimize(#[allow(unused_variables)] window: tauri::Window) {
    #[cfg(not(target_os = "android"))]
    let _ = window.minimize();
}

#[tauri::command]
pub async fn window_maximize(#[allow(unused_variables)] window: tauri::Window) {
    #[cfg(not(target_os = "android"))]
    {
        if let Ok(max) = window.is_maximized() {
            if max {
                let _ = window.unmaximize();
            } else {
                let _ = window.maximize();
            }
        } else {
            let _ = window.maximize();
        }
    }
}

#[tauri::command]
pub async fn window_close(#[allow(unused_variables)] window: tauri::Window) {
    #[cfg(not(target_os = "android"))]
    let _ = window.close();
}

#[tauri::command]
pub async fn window_start_dragging(#[allow(unused_variables)] window: tauri::Window) {
    #[cfg(not(target_os = "android"))]
    let _ = window.start_dragging();
}

// Vault commands
#[tauri::command]
pub async fn is_vault_initialized() -> Result<bool, CafError> {
    run_blocking(vault::is_vault_initialized).await
}

#[tauri::command]
pub async fn is_vault_unlocked() -> Result<bool, CafError> {
    run_blocking(vault::is_unlocked).await
}

#[tauri::command]
pub async fn auto_unlock_vault() -> Result<bool, CafError> {
    run_blocking(move || {
        let _ = vault::ensure_unlocked_key()?;
        let _ = caf_core::db::open()?;
        Ok(true)
    }).await
}

#[tauri::command]
pub async fn validate_vault_password(password: String) -> Result<bool, CafError> {
    run_blocking(move || vault::validate_password(&password)).await
}

#[tauri::command]
pub async fn lock_vault() -> Result<(), CafError> {
    run_blocking(move || {
        vault::lock();
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn change_master_password(
    old_password: String,
    new_password: String,
) -> Result<(), CafError> {
    run_blocking(move || vault::change_master_password(&old_password, &new_password)).await
}

#[tauri::command]
pub async fn reset_vault() -> Result<(), CafError> {
    run_blocking(vault::reset_vault).await
}

// Profile commands
#[tauri::command]
pub async fn list_profiles() -> Result<Vec<profiles::ProfileRecord>, CafError> {
    run_blocking(profiles::list_profiles).await
}

#[tauri::command]
pub async fn save_profile(
    input: profiles::ProfileInput,
    caller_profile_id: String,
) -> Result<profiles::ProfileRecord, CafError> {
    run_blocking(move || profiles::save_profile(input, &caller_profile_id)).await
}

#[tauri::command]
pub async fn verify_pin(profile_id: String, pin: String) -> Result<bool, CafError> {
    run_blocking(move || profiles::verify_pin(&profile_id, &pin)).await
}

// Notes sample commands (Vertical slice)
#[tauri::command]
pub async fn list_notes(
    caller_profile_id: String,
    is_owner: bool,
) -> Result<Vec<notes::NoteRecord>, CafError> {
    run_blocking(move || notes::list_notes(&caller_profile_id, is_owner)).await
}

#[tauri::command]
pub async fn save_note(
    input: notes::NoteInput,
    caller_profile_id: String,
) -> Result<notes::NoteRecord, CafError> {
    run_blocking(move || notes::save_note(input, &caller_profile_id)).await
}

#[tauri::command]
pub async fn delete_note(id: String, caller_profile_id: String) -> Result<(), CafError> {
    run_blocking(move || notes::delete_note(&id, &caller_profile_id)).await
}

// AI commands
#[tauri::command]
pub async fn get_ai_settings() -> Result<ai::AiSettings, CafError> {
    run_blocking(ai::get_settings).await
}

#[tauri::command]
pub async fn save_ai_settings(settings: ai::AiSettings) -> Result<(), CafError> {
    run_blocking(move || ai::save_settings(&settings)).await
}

#[tauri::command]
pub async fn set_ai_api_key(api_key: String) -> Result<(), CafError> {
    run_blocking(move || ai::set_ai_api_key(&api_key)).await
}

#[tauri::command]
pub async fn clear_ai_api_key() -> Result<(), CafError> {
    run_blocking(ai::clear_ai_api_key).await
}

#[tauri::command]
pub async fn ai_preview_context(level: ai::PrivacyLevel) -> Result<ai::ContextPayload, CafError> {
    run_blocking(move || ai::preview_context_for_current_session(level)).await
}

#[tauri::command]
pub async fn ai_chat(
    prompt: String,
    privacy_level: Option<ai::PrivacyLevel>,
    consent_given: Option<bool>,
) -> Result<ai::AiChatResponse, CafError> {
    run_blocking(move || {
        let session = caf_core::session::get_current_session().unwrap_or_else(|_| {
            caf_core::session::Session::new("default", "member")
        });
        ai::chat(&session, &prompt, privacy_level, consent_given.unwrap_or(false))
    })
    .await
}

#[tauri::command]
pub async fn ai_get_providers() -> Result<Vec<ai::AiProviderSummary>, CafError> {
    run_blocking(ai::get_all_providers).await
}

#[tauri::command]
pub async fn ai_save_provider(provider: ai::AiProviderConfig) -> Result<(), CafError> {
    run_blocking(move || ai::save_ai_provider(provider)).await
}

#[tauri::command]
pub async fn ai_delete_provider(id: String) -> Result<(), CafError> {
    run_blocking(move || ai::delete_ai_provider(&id)).await
}

#[tauri::command]
pub async fn ai_get_routing_matrix() -> Result<Vec<ai::TaskRouteRule>, CafError> {
    run_blocking(ai::get_task_routing_matrix).await
}

#[tauri::command]
pub async fn ai_save_routing_rule(rule: ai::TaskRouteRule) -> Result<(), CafError> {
    run_blocking(move || ai::save_task_routing_rule(rule)).await
}

#[tauri::command]
pub async fn ai_get_personas() -> Result<Vec<ai::SystemPersona>, CafError> {
    run_blocking(ai::get_user_personas).await
}

#[tauri::command]
pub async fn ai_save_persona(persona: ai::SystemPersona) -> Result<(), CafError> {
    run_blocking(move || ai::save_user_persona(persona)).await
}

#[tauri::command]
pub async fn ai_delete_persona(id: String) -> Result<(), CafError> {
    run_blocking(move || ai::delete_user_persona(&id)).await
}

#[tauri::command]
pub async fn ai_get_habits() -> Result<Vec<ai::HabitFact>, CafError> {
    run_blocking(ai::get_habit_memories).await
}

#[tauri::command]
pub async fn ai_search_habits(query: String, limit: Option<usize>) -> Result<Vec<ai::HabitFact>, CafError> {
    run_blocking(move || ai::search_habit_memories(&query, limit.unwrap_or(20))).await
}

#[tauri::command]
pub async fn ai_toggle_habit_pin(id: String) -> Result<bool, CafError> {
    run_blocking(move || ai::toggle_habit_pin_status(&id)).await
}

#[tauri::command]
pub async fn ai_delete_habit(id: String) -> Result<(), CafError> {
    run_blocking(move || ai::delete_habit_memory(&id)).await
}

#[tauri::command]
pub async fn ai_get_skills() -> Result<Vec<ai::CustomSkill>, CafError> {
    run_blocking(ai::get_all_skills).await
}

#[tauri::command]
pub async fn ai_save_skill(skill: ai::CustomSkill) -> Result<(), CafError> {
    run_blocking(move || ai::save_custom_skill(skill)).await
}

#[tauri::command]
pub async fn ai_delete_skill(id: String) -> Result<(), CafError> {
    run_blocking(move || ai::delete_custom_skill(&id)).await
}

#[tauri::command]
pub async fn ai_dispatch_task(
    task_type: String,
    query: String,
    terminal_ctx: Option<ai::TerminalContext>,
) -> Result<ai::DispatchResult, CafError> {
    let tt = ai::TaskType::from_str_opt(&task_type).unwrap_or(ai::TaskType::Chat);
    run_blocking(move || ai::dispatch_task(tt, &query, terminal_ctx)).await
}

#[tauri::command]
pub async fn ai_dispatch_task_with_skill(
    task_type: String,
    query: String,
    skill_name: Option<String>,
    terminal_ctx: Option<ai::TerminalContext>,
) -> Result<ai::DispatchResult, CafError> {
    let tt = ai::TaskType::from_str_opt(&task_type).unwrap_or(ai::TaskType::Chat);
    run_blocking(move || ai::dispatch_task_with_skill(tt, &query, skill_name, terminal_ctx)).await
}

// Feedback & Crash commands
#[tauri::command]
pub async fn submit_feedback(
    rating: i32,
    content: String,
    name: Option<String>,
    profession: Option<String>,
) -> Result<(), CafError> {
    run_blocking(move || {
        feedback::submit_feedback(rating, &content, name.as_deref(), profession.as_deref())
    })
    .await
}

#[tauri::command]
pub async fn get_pending_crash_report() -> Result<Option<crash::ScrubbedCrashReport>, CafError> {
    run_blocking(crash::pending_crash_report).await
}

#[tauri::command]
pub async fn dismiss_crash_report(id: String, never_again: Option<bool>) -> Result<(), CafError> {
    run_blocking(move || crash::dismiss_crash_report(&id, never_again.unwrap_or(false))).await
}

// Backup commands
#[tauri::command]
pub async fn export_encrypted_backup(password: String) -> Result<Vec<u8>, CafError> {
    run_blocking(move || backup::export_backup(&password)).await
}

#[tauri::command]
pub async fn import_encrypted_backup(data: Vec<u8>, password: String) -> Result<(), CafError> {
    run_blocking(move || backup::import_backup(&data, &password)).await
}

// Performance & Preferences
#[tauri::command]
pub async fn get_performance_prefs() -> Result<prefs::PerformancePrefs, CafError> {
    run_blocking(prefs::load_performance_prefs).await
}

#[tauri::command]
pub async fn set_performance_prefs(prefs: prefs::PerformancePrefs) -> Result<(), CafError> {
    run_blocking(move || prefs::save_performance_prefs(&prefs)).await
}

// ============================================================================
// Billing / CAGCC Pro licensing commands (proxies to GccBillingClient)
// ============================================================================

use caf_core::billing::{client::{BillingConfig, GccBillingClient}, state::{compute_effective_state, EffectiveState}, store};
use caf_core::billing::token::EntitlementPayload;

/// Build a GccBillingClient from the static app config (app.toml [billing]).
///
/// The base URL and public keys are baked in at compile time via app.toml.
/// For a production build, `public_keys` should contain at least one
/// `(kid, base64_standard_pubkey)` pair matching the server's signing key.
fn billing_client() -> Result<GccBillingClient, CafError> {
    use caf_core::billing::client::BillingConfig;
    // The actual values come from a compiled config or the generated app info.
    // As a stable default that works against the live API service:
    let config = BillingConfig {
        enabled: true,
        product_code: "CAGCC".to_string(),
        gcc_base_url: "https://api.fathforce.com".to_string(),
        public_keys: billing_public_keys(),
        offline_days: 14,
        refresh_hours: 6,
    };
    Ok(GccBillingClient::new(config))
}

/// Return the public keys configured for entitlement token verification.
/// In the MVP we load the current key from the server at /v1/publickey on
/// first run and cache it. For now, provide an empty vec and fall back to
/// a local default so the build compiles.
fn billing_public_keys() -> Vec<(String, String)> {
    // Baked from the live API /v1/publickey at build time.
    // kid "gcc-v1" -> Ed25519 pub key for api.fathforce.com signing.
    vec![("gcc-v1".to_string(), "LiWyLfD3NIedp4C8BEa2r/5aGRiiqYLR6VZQa3bVd3c=".to_string())]
}

/// Ensure the device has a token by checking the cached/local store.
/// Returns the device_id, creating a stable one if it doesn't exist.
fn device_id() -> Result<String, CafError> {
    store::get_device_id()?.ok_or_else(|| {
        CafError::Vault(caf_core::error::VaultError::Generic(
            "No device registered. Call billing_verify_otp or billing_activate_license first.".into(),
        ))
    })
}

// --- Tauri commands (called from frontend via invoke('billing_*')) ---------

#[tauri::command]
pub async fn billing_request_otp(email: String) -> Result<(), CafError> {
    let client = billing_client()?;
    let email_c = email.clone();
    run_blocking(move || client.request_otp(&email_c)).await
}

#[tauri::command]
pub async fn billing_verify_otp(email: String, otp_code: String) -> Result<(), CafError> {
    let client = billing_client()?;
    let email_c = email.clone();
    let code_c = otp_code.clone();
    let dev_id = device_id()?;
    let dev_name = std::env::consts::OS.to_string();
    run_blocking(move || {
        client.verify_otp(&email_c, &code_c, &dev_id, &dev_name)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn billing_activate_license(license_key: String) -> Result<(), CafError> {
    let client = billing_client()?;
    let key_c = license_key.clone();
    let dev_id = device_id()?;
    let dev_name = std::env::consts::OS.to_string();
    run_blocking(move || {
        client.activate_license(&key_c, &dev_id, &dev_name)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn billing_get_effective_state() -> Result<caf_core::billing::state::EffectiveState, CafError> {
    if caf_core::pro::OWNER_BUILD {
        return Ok(caf_core::billing::gate::owner_state());
    }
    let client = billing_client()?;
    run_blocking(move || {
        let (_payload, eff) = client.refresh_entitlement()?;
        Ok(eff)
    })
    .await
}

#[tauri::command]
pub async fn billing_create_checkout(plan_id: String) -> Result<caf_core::billing::client::CheckoutResponse, CafError> {
    let client = billing_client()?;
    let plan_c = plan_id.clone();
    run_blocking(move || client.create_checkout(&plan_c)).await
}

#[tauri::command]
pub async fn billing_poll_checkout(checkout_id: String) -> Result<String, CafError> {
    let client = billing_client()?;
    let cid_c = checkout_id.clone();
    run_blocking(move || client.poll_checkout_status(&cid_c)).await
}

#[tauri::command]
pub async fn billing_sign_out() -> Result<(), CafError> {
    store::clear_billing_state()
}

// Env Hub commands (live project overview served by env-context on loopback)
#[tauri::command]
pub async fn env_hub_state(version: Option<String>) -> Result<env_hub::EnvHubState, CafError> {
    run_blocking(move || env_hub::get_state(version.as_deref())).await
}

#[tauri::command]
pub async fn env_hub_rescan() -> Result<(), CafError> {
    run_blocking(env_hub::rescan).await
}

#[tauri::command]
pub async fn env_hub_project_context(project_id: String) -> Result<String, CafError> {
    run_blocking(move || env_hub::project_context(&project_id)).await
}

// bit.my.id link shortener
#[tauri::command]
pub async fn bitmyid_status() -> Result<bitmyid::BitStatus, CafError> {
    run_blocking(bitmyid::status).await
}

#[tauri::command]
pub async fn bitmyid_login(email: String, password: String) -> Result<bitmyid::BitStatus, CafError> {
    run_blocking(move || bitmyid::login(&email, &password)).await
}

#[tauri::command]
pub async fn bitmyid_logout() -> Result<(), CafError> {
    run_blocking(bitmyid::logout).await
}

#[tauri::command]
pub async fn bitmyid_shorten(destination: String, slug: Option<String>, title: String) -> Result<bitmyid::ShortLink, CafError> {
    run_blocking(move || bitmyid::shorten(&destination, slug.as_deref(), &title)).await
}

// GCC server commands (accounting, clients and licences live on gcc.fathforce.com)
#[tauri::command]
pub async fn gcc_login(email: String, password: String, remember: bool) -> Result<gcc::LoginOutcome, CafError> {
    run_blocking(move || gcc::login(&email, &password, remember)).await
}

#[tauri::command]
pub async fn gcc_login_2fa(user_id: String, code: String, remember: bool) -> Result<gcc::LoginOutcome, CafError> {
    run_blocking(move || gcc::login_2fa(&user_id, &code, remember)).await
}

#[tauri::command]
pub async fn gcc_session() -> Result<gcc::SessionState, CafError> {
    run_blocking(move || gcc::session()).await
}

#[tauri::command]
pub async fn gcc_logout() -> Result<bool, CafError> {
    run_blocking(move || gcc::logout()).await
}

#[tauri::command]
pub async fn gcc_list(resource: gcc::Resource) -> Result<Vec<serde_json::Value>, CafError> {
    run_blocking(move || gcc::list(resource)).await
}

#[tauri::command]
pub async fn gcc_invoice_get(id: String) -> Result<serde_json::Value, CafError> {
    run_blocking(move || gcc::invoice_get(&id)).await
}

#[tauri::command]
pub async fn gcc_invoice_save(input: gcc::InvoiceInput) -> Result<serde_json::Value, CafError> {
    run_blocking(move || gcc::invoice_save(&input)).await
}

#[tauri::command]
pub async fn gcc_invoice_status(id: String, status: String) -> Result<serde_json::Value, CafError> {
    run_blocking(move || gcc::invoice_status(&id, &status)).await
}

#[tauri::command]
pub async fn gcc_invoice_delete(id: String) -> Result<(), CafError> {
    run_blocking(move || gcc::invoice_delete(&id)).await
}

#[tauri::command]
pub async fn gcc_invoice_public_link(id: String) -> Result<String, CafError> {
    run_blocking(move || gcc::invoice_public_link(&id)).await
}

#[tauri::command]
pub async fn gcc_invoice_pdf(id: String, path: String) -> Result<(), CafError> {
    run_blocking(move || gcc::invoice_pdf(&id, std::path::Path::new(&path))).await
}

#[tauri::command]
pub async fn gcc_transaction_save(input: gcc::TransactionInput) -> Result<serde_json::Value, CafError> {
    run_blocking(move || gcc::transaction_save(&input)).await
}

#[tauri::command]
pub async fn gcc_transaction_delete(id: String) -> Result<(), CafError> {
    run_blocking(move || gcc::transaction_delete(&id)).await
}

#[tauri::command]
pub async fn gcc_client_save(input: gcc::ClientInput) -> Result<serde_json::Value, CafError> {
    run_blocking(move || gcc::client_save(&input)).await
}

#[tauri::command]
pub async fn gcc_client_deactivate(id: String) -> Result<(), CafError> {
    run_blocking(move || gcc::client_deactivate(&id)).await
}

#[tauri::command]
pub async fn gcc_project_save(input: gcc::ProjectInput) -> Result<Option<String>, CafError> {
    run_blocking(move || gcc::project_save(&input)).await
}

#[tauri::command]
pub async fn gcc_project_archive(id: String) -> Result<(), CafError> {
    run_blocking(move || gcc::project_archive(&id)).await
}

#[tauri::command]
pub async fn gcc_content_save(input: gcc::ContentInput) -> Result<(), CafError> {
    run_blocking(move || gcc::content_save(&input)).await
}

#[tauri::command]
pub async fn gcc_content_publish(id: String) -> Result<(), CafError> {
    run_blocking(move || gcc::content_publish(&id)).await
}

#[tauri::command]
pub async fn gcc_content_delete(id: String) -> Result<(), CafError> {
    run_blocking(move || gcc::content_delete(&id)).await
}

#[tauri::command]
pub async fn gcc_license_issue(input: gcc::LicenseInput) -> Result<serde_json::Value, CafError> {
    run_blocking(move || gcc::license_issue(&input)).await
}

#[tauri::command]
pub async fn gcc_license_revoke(id: String, reason: String) -> Result<(), CafError> {
    run_blocking(move || gcc::license_revoke(&id, &reason)).await
}

#[tauri::command]
pub async fn gcc_license_resend(id: String) -> Result<(), CafError> {
    run_blocking(move || gcc::license_resend(&id)).await
}
