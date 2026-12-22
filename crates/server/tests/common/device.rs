//! A phone or laptop that keeps one passkey.

use async_trait::async_trait;
use passkey_authenticator::{Authenticator, UiHint, UserCheck, UserValidationMethod};
use passkey_client::{Client, DefaultClientData};
use passkey_crypto::AvailableBackend;
use passkey_types::Passkey;
use passkey_types::ctap2::{Aaguid, Ctap2Error};
use passkey_types::webauthn::{CredentialCreationOptions, CredentialRequestOptions};
use public_suffix::PublicSuffixList;
use serde_json::{Value, from_value, to_value};
use url::Url;

use super::ADDRESS;

/// Confirms everything.
struct Owner;

#[async_trait]
impl UserValidationMethod for Owner {
    type PasskeyItem = Passkey;

    async fn check_user<'a>(
        &self,
        _: UiHint<'a, Passkey>,
        presence: bool,
        verification: bool,
    ) -> Result<UserCheck, Ctap2Error> {
        Ok(UserCheck { presence, verification })
    }

    fn is_presence_enabled(&self) -> bool {
        true
    }

    fn is_verification_enabled(&self) -> Option<bool> {
        Some(true)
    }
}

pub struct Device(Client<Option<Passkey>, Owner, AvailableBackend, PublicSuffixList, ()>);

impl Device {
    pub fn new() -> Self {
        let authenticator = Authenticator::new(Aaguid::new_empty(), None, Owner, AvailableBackend);
        Self(Client::new(authenticator))
    }

    pub async fn create(&mut self, options: &Value) -> Value {
        let options =
            CredentialCreationOptions { public_key: from_value(options.clone()).unwrap() };
        let created = self.0.register(&address(), options, DefaultClientData).await;
        to_value(created.unwrap()).unwrap()
    }

    pub async fn prove(&mut self, options: &Value) -> Value {
        let options = CredentialRequestOptions { public_key: from_value(options.clone()).unwrap() };
        let proof = self.0.authenticate(&address(), options, DefaultClientData).await;
        to_value(proof.unwrap()).unwrap()
    }
}

fn address() -> Url {
    ADDRESS.parse().unwrap()
}
