// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Who is signed in, and the user MRIs built from IDs.
//!
//! Teams names people by MRI: `8:orgid:{object id}` for a work (Entra)
//! account, `8:live:.cid.{hex}` (or `8:live:{skype name}`) for a personal
//! Microsoft account, `28:…` for bots and so on. The signed-in account's
//! identity ([`AccountIdentity`]) is filled in once, when the tokens are
//! stored at sign-in and refresh ([`crate::config::Config`]), and every
//! caller reads it from there instead of decoding the access token.
//!
//! This module is the only place that turns a bare object ID into an
//! `8:orgid:` MRI ([`work_user_mri`], [`user_mri`]); everyone else keeps
//! the MRI they were given, whatever its prefix.

use serde::{Deserialize, Serialize};

/// A work (Entra ID) user's MRI prefix.
pub const WORK_PREFIX: &str = "8:orgid:";
/// A personal Microsoft account's MRI prefix.
pub const PERSONAL_PREFIX: &str = "8:live:";

/// What kind of account is signed in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AccountKind {
    /// A work or school account: `8:orgid:` MRI, a tenant, JWT access tokens.
    #[default]
    Work,
    /// A personal Microsoft account (Teams free): `8:live:` MRI, no tenant,
    /// opaque access tokens. Filled in from the Skype token by the personal
    /// sign-in (TASK-0292).
    Personal,
}

/// The signed-in account's identity.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountIdentity {
    #[serde(default)]
    pub kind: AccountKind,
    /// The user's own MRI (`8:orgid:{oid}` or `8:live:…`).
    pub mri: String,
    /// The account's object ID: the Entra `oid` for a work account. For a
    /// personal account, the ID the personal sign-in records (TASK-0292).
    pub object_id: String,
    /// The work tenant; personal accounts have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tenant_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    /// The sign-in name (user@domain, or a personal account's email).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upn: Option<String>,
}

impl AccountIdentity {
    /// A work account's identity from its Entra object ID.
    pub fn work(
        object_id: &str,
        tenant_id: Option<String>,
        display_name: Option<String>,
        upn: Option<String>,
    ) -> Self {
        Self {
            kind: AccountKind::Work,
            mri: work_user_mri(object_id),
            object_id: object_id.to_string(),
            tenant_id,
            display_name,
            upn,
        }
    }

    /// A work account's identity from its access token (a JWT): `oid`,
    /// `tid`, `name` and `upn` (else `unique_name`). None when the token
    /// isn't a work JWT with an object ID (such as a personal account's
    /// opaque token).
    pub fn from_work_token(token: &str) -> Option<Self> {
        let oid = jwt_claim(token, "oid").filter(|o| is_guid(o))?;
        Some(Self::work(
            &oid,
            tenant_id_from_jwt(token),
            jwt_claim(token, "name").filter(|n| !n.trim().is_empty()),
            jwt_claim(token, "upn")
                .or_else(|| jwt_claim(token, "unique_name"))
                .filter(|n| n.contains('@')),
        ))
    }

    /// A personal account's identity from its sign-in's OpenID token
    /// (`name`, `preferred_username`, `oid`): the `oid` is
    /// `00000000-0000-0000-<cid>`, and the MRI is `8:live:.cid.<cid>` with
    /// the cid's leading zeros dropped, as Teams writes it (OST Personal 2:
    /// oid `…-0ca2-738c364862c6`, MRI `8:live:.cid.ca2738c364862c6`). The
    /// Skype token's `skypeid` replaces the MRI once known
    /// ([`Self::with_skype_id`]). None for a token that isn't a personal
    /// account's (no such `oid`).
    pub fn from_personal_id_token(id_token: &str) -> Option<Self> {
        let oid = jwt_claim(id_token, "oid").filter(|o| is_guid(o))?;
        let cid = personal_cid(&oid)?;
        let email = jwt_claim(id_token, "preferred_username")
            .or_else(|| jwt_claim(id_token, "email"))
            .filter(|e| !e.trim().is_empty());
        Some(Self {
            kind: AccountKind::Personal,
            mri: format!("{PERSONAL_PREFIX}.cid.{cid}"),
            object_id: oid,
            tenant_id: None,
            display_name: jwt_claim(id_token, "name").filter(|n| !n.trim().is_empty()),
            upn: email,
        })
    }

    /// The personal identity with the MRI from the Skype token's `skypeid`
    /// (`live:.cid.…`, or an old Skype name, whose MRI is `8:<name>`; never
    /// a work account's `8:orgid:`).
    pub fn with_skype_id(mut self, skype_id: &str) -> Self {
        let id = skype_id.trim();
        if self.is_personal() && !id.is_empty() {
            self.mri = if has_type_prefix(id) {
                id.to_string()
            } else {
                format!("8:{id}")
            };
        }
        self
    }

    pub fn is_personal(&self) -> bool {
        self.kind == AccountKind::Personal
    }

    /// Whether `mri_or_id` names this account: its MRI, or its bare
    /// object ID (ignoring case, as Teams' IDs vary in case).
    pub fn is_me(&self, mri_or_id: &str) -> bool {
        let s = mri_or_id.trim();
        !s.is_empty()
            && (s.eq_ignore_ascii_case(&self.mri) || s.eq_ignore_ascii_case(&self.object_id))
    }

    /// Whether `sender` (an MRI kept with a message or a draft, or a bare
    /// object ID) is this account: `Some(true)` it is, `Some(false)` it is
    /// another account, `None` when that can't be told. A personal account
    /// is one person under its cid form (`8:live:.cid.…`) and its Skype ID
    /// (`8:live:…`, or an old Skype name's `8:…`): until this sign-in knows
    /// its Skype ID (its MRI still the cid form), a Skype ID sender can't
    /// be told apart (0.6.1: that holds a message back, never deletes).
    pub fn same_account(&self, sender: &str) -> Option<bool> {
        let s = sender.trim().to_ascii_lowercase();
        if s.is_empty() || self.object_id.trim().is_empty() {
            return None;
        }
        if self.is_me(&s) {
            return Some(true);
        }
        // A work account's MRI, or a bare object ID: its object ID decides.
        if work_object_id(&s).is_some() || is_guid(&s) {
            return Some(false);
        }
        if !self.is_personal() {
            // (A work account's messages carry its `8:orgid:` MRI.)
            return Some(false);
        }
        let mine = personal_cid(&self.object_id);
        if let Some(cid) = s.strip_prefix("8:live:.cid.") {
            let cid = cid.trim_start_matches('0');
            return Some(mine.as_deref() == Some(cid));
        }
        // A Skype ID: told only once this sign-in knows its own.
        let knows_skype_id = !self.mri.to_ascii_lowercase().starts_with("8:live:.cid.");
        knows_skype_id.then_some(false)
    }
}

/// The cid (lower-case hex, no leading zeros) in a personal account's
/// `oid` (`00000000-0000-0000-<cid as 4+12 hex>`); None for a work
/// account's object ID.
pub(crate) fn personal_cid(oid: &str) -> Option<String> {
    let hex: String = oid.chars().filter(|c| *c != '-').collect();
    if hex.len() != 32 || !hex.is_ascii() {
        return None;
    }
    let (zeros, cid) = hex.split_at(16);
    if zeros.chars().any(|c| c != '0') {
        return None;
    }
    let cid = cid.trim_start_matches('0').to_ascii_lowercase();
    (!cid.is_empty()).then_some(cid)
}

/// A work user's MRI from their Entra object ID (`8:orgid:{oid}`).
pub fn work_user_mri(object_id: &str) -> String {
    format!("{WORK_PREFIX}{object_id}")
}

/// A resource account's (application endpoint's) MRI from its object ID
/// (`28:orgid:{oid}`), such as a call queue or auto attendant.
pub fn app_endpoint_mri(object_id: &str) -> String {
    format!("28:orgid:{object_id}")
}

/// An MRI for an ID that may already be one: an MRI (`8:live:…`, `28:…`)
/// is kept as it is, a Skype ID (`orgid:…`, `live:…`) gets its `8:`, and
/// a bare object ID is a work user's (`8:orgid:{oid}`).
pub fn user_mri(id: &str) -> String {
    let id = id.trim();
    if has_type_prefix(id) {
        id.to_string()
    } else if id.contains(':') {
        format!("8:{id}")
    } else {
        work_user_mri(id)
    }
}

/// The Entra object ID in a work user's MRI (`8:orgid:{oid}`); None for
/// any other kind of MRI.
pub fn work_object_id(mri: &str) -> Option<&str> {
    mri.strip_prefix(WORK_PREFIX).filter(|o| !o.is_empty())
}

/// The ID part of an MRI, without its type: the object ID of
/// `8:orgid:{oid}`, `live:.cid.…` of a personal MRI, the app ID of a
/// `28:` bot; a string that isn't an MRI comes back as it is.
pub fn mri_id(mri: &str) -> &str {
    if let Some(oid) = work_object_id(mri) {
        return oid;
    }
    if has_type_prefix(mri) {
        let rest = &mri[mri.find(':').map_or(0, |i| i + 1)..];
        return rest.strip_prefix("orgid:").unwrap_or(rest);
    }
    mri
}

/// Whether an MRI names a person (`8:…`: work, personal, guest), not a
/// bot (`28:`), a phone number (`4:`) or a thread.
pub fn is_person_mri(mri: &str) -> bool {
    mri.starts_with("8:") && mri.len() > 2
}

/// The longest phone number id ([`is_phone_mri`]) OST sends or accepts:
/// E.164 allows 15 digits; this leaves room for a dial string's `*` and
/// `#` and an extension.
pub const MAX_PHONE_MRI: usize = 64;

/// Whether an id is a phone number's (`4:`): an optional `+`, then digits,
/// `*` and `#` only, then an optional `;ext=` and digits, at most
/// [`MAX_PHONE_MRI`] long. Teams' people picker makes `4:` ids of any
/// typed text ("john.doe" is `4:5646.363`); only these are rung, put in a
/// chat or sent anywhere.
pub fn is_phone_mri(mri: &str) -> bool {
    let Some(rest) = mri.strip_prefix("4:") else {
        return false;
    };
    if mri.len() > MAX_PHONE_MRI {
        return false;
    }
    let (number, ext) = match rest.split_once(";ext=") {
        Some((n, e)) => (n, Some(e)),
        None => (rest, None),
    };
    let digits = number.strip_prefix('+').unwrap_or(number);
    !digits.is_empty()
        && digits
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b'*' || b == b'#')
        && ext.is_none_or(|e| !e.is_empty() && e.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether an id is a work account's (`8:orgid:` and an Entra object id:
/// hex digits and dashes).
pub fn is_work_mri(mri: &str) -> bool {
    work_object_id(mri).is_some_and(|o| o.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'))
}

/// Whether an MRI names someone on Teams free (a personal Microsoft
/// account, `8:live:…`, or one of Teams free's other consumer kinds), whom
/// a work account sees as an external, unmanaged Teams user. Teams' work
/// client lists the consumer prefixes `live`, `sip_profile`, `myspace`,
/// `c2c`, `sms`, `facebook` and `fb` after `8:` (TFL-js MRI constants, see
/// docs/research/personal-accounts-protocol.md §4).
pub fn is_consumer_mri(mri: &str) -> bool {
    let Some(rest) = mri.strip_prefix("8:") else {
        return false;
    };
    // An old Skype account keeps its Skype name as its MRI (`8:bart.ost1`,
    // `8:csd_111`; Teams free's people search, 2026-11-28).
    if is_skype_name(rest) {
        return true;
    }
    [
        "live",
        "sip_profile",
        "myspace",
        "c2c",
        "sms",
        "facebook",
        "fb",
    ]
    .iter()
    .any(|p| {
        rest.strip_prefix(p)
            .and_then(|r| r.strip_prefix(':'))
            .is_some_and(|r| !r.is_empty())
    })
}

/// A Skype name (`bart.ost1`, `csd_111`): a letter, then letters, digits
/// and `.`, `,`, `_`, `-`, 6 to 32 characters in all, no colon.
pub fn is_skype_name(s: &str) -> bool {
    (6..=32).contains(&s.len())
        && s.starts_with(|c: char| c.is_ascii_alphabetic())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".,_-".contains(&b))
}

/// `{digits}:` at the start, as every MRI has (`8:`, `28:`, `4:`, `19:`).
fn has_type_prefix(s: &str) -> bool {
    s.split_once(':').is_some_and(|(t, rest)| {
        !t.is_empty() && !rest.is_empty() && t.bytes().all(|b| b.is_ascii_digit())
    })
}

/// The user's MRI from a Skype token's `skypeid` claim (`orgid:{oid}`,
/// `live:.cid.…`, `teamsvisitor:…`), falling back to its `oid` claim.
pub fn mri_from_skype_token(token: &str) -> Option<String> {
    if let Some(id) = jwt_claim(token, "skypeid").filter(|s| !s.is_empty()) {
        return Some(user_mri(&id));
    }
    jwt_claim(token, "oid")
        .filter(|o| is_guid(o))
        .map(|o| work_user_mri(&o))
}

/// Read one string claim from a JWT payload without verifying the token.
///
/// Tokens here were issued to us by Azure AD over TLS; claims read this way
/// are used only for display and routing, never for authorization.
pub(crate) fn jwt_claim(token: &str, claim: &str) -> Option<String> {
    use base64::Engine;
    let payload = token.split('.').nth(1)?;
    let decoded = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload.trim_end_matches('='))
        .ok()?;
    let json: serde_json::Value = serde_json::from_slice(&decoded).ok()?;
    Some(json.get(claim)?.as_str()?.to_string())
}

pub(crate) fn is_guid(s: &str) -> bool {
    s.len() == 36
        && s.chars().enumerate().all(|(i, c)| {
            matches!(i, 8 | 13 | 18 | 23) == (c == '-') && (c == '-' || c.is_ascii_hexdigit())
        })
}

/// Read the `tid` (tenant id) claim, accepting only a GUID.
pub(crate) fn tenant_id_from_jwt(token: &str) -> Option<String> {
    jwt_claim(token, "tid").filter(|t| is_guid(t))
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;
    use base64::Engine;

    fn jwt_with(payload: &str) -> String {
        let enc = base64::engine::general_purpose::URL_SAFE_NO_PAD;
        format!(
            "{}.{}.sig",
            enc.encode(b"{\"alg\":\"none\"}"),
            enc.encode(payload)
        )
    }

    const OID: &str = "4287e791-1b98-4963-8b94-281c50472683";
    const TID: &str = "09a28c80-30f0-4c4d-98ba-0f7f8d19b780";

    fn personal(mri: &str) -> AccountIdentity {
        AccountIdentity {
            kind: AccountKind::Personal,
            mri: mri.into(),
            object_id: "00000000-0000-0000-0ca2-738c364862c6".into(),
            tenant_id: None,
            display_name: None,
            upn: None,
        }
    }

    /// 0.6.1: one person's every id is this account, another person's id
    /// is another account, and what can't be told is neither.
    #[test]
    fn same_account_tells_one_persons_ids_from_anothers() {
        // A work account: its MRI or object ID in any case; its tenant
        // doesn't change who it is (v0.6.0 signs in to the home tenant
        // only: no guest identity, no tenant switch).
        let me = AccountIdentity::work(OID, Some(TID.into()), None, None);
        for s in [
            format!("8:orgid:{OID}"),
            format!("8:orgid:{OID}").to_uppercase(),
            OID.to_uppercase(),
            format!(" 8:orgid:{OID} "),
        ] {
            assert_eq!(me.same_account(&s), Some(true), "{s}");
        }
        let elsewhere = AccountIdentity::work(OID, Some("another-tenant".into()), None, None);
        assert_eq!(
            elsewhere.same_account(&format!("8:orgid:{OID}")),
            Some(true)
        );
        let other = "0b0b0b0b-0000-4000-8000-00000000000b";
        assert_eq!(me.same_account(&format!("8:orgid:{other}")), Some(false));
        assert_eq!(me.same_account(other), Some(false));
        assert_eq!(me.same_account("8:live:.cid.ca2738c364862c6"), Some(false));
        assert_eq!(me.same_account(""), None);
        // A personal account that knows its Skype ID: its cid form (with or
        // without leading zeros, any case), its Skype ID and its object ID.
        let known = personal("8:live:someone_1");
        for s in [
            "8:live:someone_1",
            "8:LIVE:SOMEONE_1",
            "8:live:.cid.ca2738c364862c6",
            "8:live:.cid.0CA2738C364862C6",
            "00000000-0000-0000-0ca2-738c364862c6",
        ] {
            assert_eq!(known.same_account(s), Some(true), "{s}");
        }
        assert_eq!(
            known.same_account("8:live:.cid.1111111111111111"),
            Some(false)
        );
        assert_eq!(known.same_account("8:live:someone_else"), Some(false));
        assert_eq!(known.same_account("8:oldskypename"), Some(false));
        assert_eq!(known.same_account(&format!("8:orgid:{OID}")), Some(false));
        // Its Skype ID not known yet (the MRI still the cid form): its cid
        // form is sure either way, a Skype ID can't be told.
        let early = personal("8:live:.cid.ca2738c364862c6");
        assert_eq!(
            early.same_account("8:live:.cid.ca2738c364862c6"),
            Some(true)
        );
        assert_eq!(
            early.same_account("8:live:.cid.1111111111111111"),
            Some(false)
        );
        assert_eq!(early.same_account("8:live:someone_1"), None);
        assert_eq!(early.same_account("8:oldskypename"), None);
        // No object ID (an identity not known yet): nothing is told.
        let unknown = AccountIdentity {
            object_id: String::new(),
            ..me.clone()
        };
        assert_eq!(unknown.same_account(&format!("8:orgid:{other}")), None);
    }

    #[test]
    fn work_identity_from_the_access_token() {
        let t = jwt_with(&format!(
            r#"{{"oid":"{OID}","tid":"{TID}","name":"OST Test 1","upn":"ost-test1@x.com"}}"#
        ));
        let me = AccountIdentity::from_work_token(&t).unwrap();
        assert_eq!(me.kind, AccountKind::Work);
        assert_eq!(me.mri, format!("8:orgid:{OID}"));
        assert_eq!(me.object_id, OID);
        assert_eq!(me.tenant_id.as_deref(), Some(TID));
        assert_eq!(me.display_name.as_deref(), Some("OST Test 1"));
        assert_eq!(me.upn.as_deref(), Some("ost-test1@x.com"));
        assert!(me.is_me(&me.mri.to_uppercase()) && me.is_me(OID) && !me.is_me("8:orgid:x"));
        assert!(!me.is_me(""));
    }

    #[test]
    fn personal_identity_from_the_id_token() {
        // OST Personal 2's (captured 2026-11-27): the cid drops its zero.
        let t = jwt_with(
            r#"{"oid":"00000000-0000-0000-0ca2-738c364862c6","tid":"9188040d-6c67-4c5b-b112-36a304b66dad","name":"OST Personal 2","preferred_username":"ost-personal2-0238@outlook.com"}"#,
        );
        let me = AccountIdentity::from_personal_id_token(&t).unwrap();
        assert!(me.is_personal());
        assert_eq!(me.mri, "8:live:.cid.ca2738c364862c6");
        assert_eq!(me.tenant_id, None);
        assert_eq!(me.display_name.as_deref(), Some("OST Personal 2"));
        assert_eq!(me.upn.as_deref(), Some("ost-personal2-0238@outlook.com"));
        let me = me.with_skype_id("live:.cid.ca2738c364862c6");
        assert_eq!(me.mri, "8:live:.cid.ca2738c364862c6");
        // An old Skype name stays a consumer ID, not 8:orgid:.
        assert_eq!(
            me.clone().with_skype_id("ost.skype.name").mri,
            "8:ost.skype.name"
        );
        // A work account's OpenID token isn't a personal identity.
        let work = jwt_with(&format!(r#"{{"oid":"{OID}","name":"x"}}"#));
        assert_eq!(AccountIdentity::from_personal_id_token(&work), None);
    }

    #[test]
    fn no_work_identity_without_an_object_id() {
        // A personal account's opaque token, or a JWT without a GUID oid.
        assert_eq!(
            AccountIdentity::from_work_token("EwB4A8l6BAAU…opaque"),
            None
        );
        assert_eq!(
            AccountIdentity::from_work_token(&jwt_with(r#"{"oid":"nope"}"#)),
            None
        );
        let t = jwt_with(&format!(
            r#"{{"oid":"{OID}","unique_name":"u@x","name":" "}}"#
        ));
        let me = AccountIdentity::from_work_token(&t).unwrap();
        assert_eq!(me.upn.as_deref(), Some("u@x"));
        assert_eq!((me.display_name, me.tenant_id), (None, None));
    }

    #[test]
    fn user_mris_keep_their_prefix() {
        assert_eq!(user_mri(OID), format!("8:orgid:{OID}"));
        assert_eq!(
            user_mri("8:live:.cid.0123456789abcdef"),
            "8:live:.cid.0123456789abcdef"
        );
        assert_eq!(
            user_mri("live:.cid.0123456789abcdef"),
            "8:live:.cid.0123456789abcdef"
        );
        assert_eq!(user_mri("orgid:abc"), "8:orgid:abc");
        assert_eq!(user_mri("28:bot-id"), "28:bot-id");
        assert_eq!(user_mri(" 8:orgid:a "), "8:orgid:a");
        assert_eq!(work_object_id("8:orgid:a"), Some("a"));
        assert_eq!(work_object_id("8:live:a"), None);
        assert_eq!(work_object_id("8:orgid:"), None);
        assert_eq!(mri_id("8:orgid:a"), "a");
        assert_eq!(mri_id("8:live:.cid.1"), "live:.cid.1");
        assert_eq!(mri_id("28:orgid:bot"), "bot");
        assert_eq!(mri_id("28:bot"), "bot");
        assert_eq!(mri_id("a"), "a");
        assert!(is_person_mri("8:live:x") && is_person_mri("8:orgid:x"));
        assert!(is_consumer_mri("8:live:.cid.ca2738c364862c6"));
        assert!(is_consumer_mri("8:live:someskypename"));
        assert!(!is_consumer_mri(
            "8:orgid:9edcc62f-2f4b-4f55-bbf9-02c7cbaadbb5"
        ));
        assert!(!is_consumer_mri("8:live:") && !is_consumer_mri("8:liveabc:x"));
        assert!(!is_consumer_mri("28:live:x") && !is_consumer_mri("8:teamsvisitor:x"));
        // Old Skype names.
        assert!(is_consumer_mri("8:bart.ost1") && is_consumer_mri("8:csd_111"));
        assert!(!is_consumer_mri("8:abc") && !is_consumer_mri("8:orgid:"));
        assert!(!is_person_mri("28:x") && !is_person_mri("8:"));
    }

    #[test]
    fn skype_token_mri() {
        let work = jwt_with(&format!(r#"{{"skypeid":"orgid:{OID}"}}"#));
        assert_eq!(mri_from_skype_token(&work), Some(format!("8:orgid:{OID}")));
        let personal = jwt_with(r#"{"skypeid":"live:.cid.0123456789abcdef"}"#);
        assert_eq!(
            mri_from_skype_token(&personal).as_deref(),
            Some("8:live:.cid.0123456789abcdef")
        );
        let oid_only = jwt_with(&format!(r#"{{"oid":"{OID}"}}"#));
        assert_eq!(
            mri_from_skype_token(&oid_only),
            Some(format!("8:orgid:{OID}"))
        );
        assert_eq!(mri_from_skype_token("x"), None);
    }

    #[test]
    fn identity_round_trips_through_toml() {
        let me = AccountIdentity::work(OID, Some(TID.into()), Some("A".into()), None);
        #[derive(Serialize, Deserialize)]
        struct W {
            identity: AccountIdentity,
        }
        let s = toml::to_string(&W {
            identity: me.clone(),
        })
        .unwrap();
        assert!(s.contains("kind = \"work\""));
        assert_eq!(toml::from_str::<W>(&s).unwrap().identity, me);
    }

    /// A `4:` id is a number's characters only (TASK-0568): what Teams'
    /// picker makes of any other text isn't one.
    #[test]
    fn phone_ids_are_numbers_only() {
        for ok in [
            "4:+18055550100",
            "4:8055550100",
            "4:*123#",
            "4:8055550100;ext=5",
            "4:+11",
        ] {
            assert!(is_phone_mri(ok), "{ok}");
        }
        let long = format!("4:+{}", "1".repeat(MAX_PHONE_MRI));
        for bad in [
            "4:",
            "4:+",
            "4:5646.363",
            "4:2@2.266",
            "4:+1 805",
            "4:8055550100;ext=",
            "4:8055550100;ext=5a",
            "4:<b>",
            "4:+1\"}",
            "8:orgid:x",
            long.as_str(),
        ] {
            assert!(!is_phone_mri(bad), "{bad}");
        }
        assert!(is_work_mri("8:orgid:9edcc62f-2f4b-4f55-bbf9-02c7cbaadbb5"));
        for bad in ["8:orgid:", "8:live:.cid.1", "8:orgid:x/y", "28:bot", "4:+1"] {
            assert!(!is_work_mri(bad), "{bad}");
        }
    }
}
