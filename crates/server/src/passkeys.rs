use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use serde::Serialize;
use serde_json::Value;
use tesseract_core::{SignIn, SignInMethod, Tesseract, Token, User};
use utoipa::ToSchema;
use webauthn_rs::prelude::{
    DiscoverableAuthentication, Passkey, PasskeyRegistration, PublicKeyCredential,
    RegisterPublicKeyCredential,
};
use webauthn_rs::{Webauthn, WebauthnBuilder};
use webauthn_rs_proto::ResidentKeyRequirement;

use crate::WebAddress;
use crate::attempts::Attempts;
use crate::error::{ApiError, Result};

pub struct Passkeys {
    webauthn: Webauthn,
    registrations: Attempts<Registration>,
    sign_ins: Attempts<DiscoverableAuthentication>,
}

struct Registration {
    user: User,
    invitation: Option<Token>,
    state: PasskeyRegistration,
}

/// The first step with a passkey
#[derive(Serialize, ToSchema)]
pub struct PasskeyOptions {
    /// Send this back in the second step. Valid for 5 minutes
    attempt: String,
    /// For `PublicKeyCredential.parseCreationOptionsFromJSON` or `parseRequestOptionsFromJSON`
    #[schema(value_type = Object)]
    options: Value,
}

impl Passkeys {
    pub fn new(address: &WebAddress) -> Self {
        let webauthn = WebauthnBuilder::new(address.domain(), address.url())
            .and_then(|builder| builder.rp_name("Tesseract").build())
            .expect("a web address has a domain");
        Self { webauthn, registrations: Attempts::default(), sign_ins: Attempts::default() }
    }

    pub async fn start_registration(
        &self,
        tesseract: &Tesseract,
        user: User,
        invitation: Option<Token>,
    ) -> Result<PasskeyOptions> {
        let sign_ins = tesseract.sign_ins(&user).await?;
        let existing = sign_ins.iter().filter_map(|sign_in| match &sign_in.method {
            SignInMethod::Passkey { credential, .. } => Some(from_json::<Passkey>(credential)),
            SignInMethod::Account { .. } => None,
        });
        let existing =
            existing.map(|passkey| Ok(passkey?.cred_id().clone())).collect::<Result<Vec<_>>>()?;

        let (mut challenge, state) = self
            .webauthn
            .start_passkey_registration(user.id.0, &user.name, &user.name, Some(existing))
            .map_err(internal)?;
        // The passkey must know its user, because nobody types a name to sign in.
        let selection = challenge.public_key.authenticator_selection.get_or_insert_default();
        selection.resident_key = Some(ResidentKeyRequirement::Required);
        selection.require_resident_key = true;

        let options = serde_json::to_value(challenge.public_key).map_err(internal)?;
        let attempt = self.registrations.start(Registration { user, invitation, state });
        Ok(PasskeyOptions { attempt, options })
    }

    pub async fn finish_registration(
        &self,
        tesseract: &Tesseract,
        attempt: &str,
        credential: Value,
        name: &str,
    ) -> Result<(User, SignIn)> {
        let registration = self.registrations.finish(attempt).ok_or(ApiError::AttemptExpired)?;
        let Registration { user, invitation, state } = registration;
        let credential: RegisterPublicKeyCredential =
            serde_json::from_value(credential).map_err(refused)?;
        let passkey =
            self.webauthn.finish_passkey_registration(&credential, &state).map_err(refused)?;
        let method = method(&passkey)?;
        let sign_in = tesseract.add_sign_in(&user, method, name, invitation.as_ref()).await?;
        Ok((user, sign_in))
    }

    pub fn start_sign_in(&self) -> Result<PasskeyOptions> {
        let (challenge, state) =
            self.webauthn.start_discoverable_authentication().map_err(internal)?;
        let options = serde_json::to_value(challenge.public_key).map_err(internal)?;
        Ok(PasskeyOptions { attempt: self.sign_ins.start(state), options })
    }

    /// Returns the way to sign in with the passkey's new state.
    pub async fn finish_sign_in(
        &self,
        tesseract: &Tesseract,
        attempt: &str,
        credential: Value,
    ) -> Result<(User, SignIn)> {
        let state = self.sign_ins.finish(attempt).ok_or(ApiError::AttemptExpired)?;
        let credential: PublicKeyCredential =
            serde_json::from_value(credential).map_err(refused)?;
        let (user_id, id) =
            self.webauthn.identify_discoverable_authentication(&credential).map_err(refused)?;
        let (user, mut sign_in) = tesseract
            .passkey(&BASE64_URL_SAFE_NO_PAD.encode(id))
            .await
            .map_err(|error| match error {
                tesseract_core::Error::NotFound(_) => ApiError::PasskeyRefused,
                error => error.into(),
            })?;
        let SignInMethod::Passkey { credential: stored, .. } = &sign_in.method else {
            return Err(ApiError::PasskeyRefused);
        };
        let mut passkey: Passkey = from_json(stored)?;
        let result = self
            .webauthn
            .finish_discoverable_authentication_v2(&credential, state, &passkey)
            .map_err(refused)?;
        if user.id.0 != user_id {
            return Err(ApiError::PasskeyRefused);
        }
        passkey.update_credential(&result);
        sign_in.method = method(&passkey)?;
        Ok((user, sign_in))
    }
}

fn method(passkey: &Passkey) -> Result<SignInMethod> {
    let credential_id = BASE64_URL_SAFE_NO_PAD.encode(passkey.cred_id());
    let credential = serde_json::to_string(passkey).map_err(internal)?;
    Ok(SignInMethod::Passkey { credential_id, credential })
}

fn from_json<T: serde::de::DeserializeOwned>(json: &str) -> Result<T> {
    serde_json::from_str(json).map_err(internal)
}

fn internal(error: impl std::error::Error + Send + Sync + 'static) -> ApiError {
    ApiError::Internal(error.into())
}

fn refused(error: impl std::error::Error) -> ApiError {
    tracing::info!("refused a passkey: {error}");
    ApiError::PasskeyRefused
}
