//! Verification of inbound email authenticity via the `Authentication-Results`
//! header (RFC 8601) stamped by the receiving MTA.
//!
//! The `From` header of an email is trivially forgeable. The receiving mail
//! server, however, evaluates SPF/DKIM/DMARC on delivery and records the
//! outcome in an `Authentication-Results` header that it *prepends* to the
//! message. We trust that header — not the sender address — to decide whether
//! an alarm or roster email really originates from the claimed sender.
//!
//! Forgery resistance: an attacker can include their own fake
//! `Authentication-Results` header in the message they submit, but the
//! receiving MTA always prepends its own above it. Only the topmost header is
//! trusted; with a configured authserv-id it must also carry that id.
//!
//! A bare `spf=pass` or `dkim=pass` proves nothing about `From`: anyone passes
//! SPF and DKIM for a domain of their own and writes any `From` they like. A
//! result only counts when it is *aligned* with the `From` domain, the way
//! DMARC defines it: `dmarc=pass header.from=<from domain>`, `dkim=pass` with
//! an aligned `header.d`, or `spf=pass` with an aligned `smtp.mailfrom`.

use mail_parser::Message;

use crate::config::MailAuthConfig;

/// Outcome of inspecting the Authentication-Results headers of a message.
pub struct MailAuthCheck {
    pub passed: bool,
    /// Human-readable reason, for logging and audit trails.
    pub detail: String,
}

/// Checks whether a trusted Authentication-Results header reports a passing
/// SPF, DKIM, or DMARC evaluation. Returns pass immediately when the check is
/// disabled in config.
pub fn verify_authentication_results(
    parsed: &Message<'_>,
    config: &MailAuthConfig,
) -> MailAuthCheck {
    if !config.require_auth_results {
        return MailAuthCheck {
            passed: true,
            detail: "authentication check disabled".to_string(),
        };
    }

    // Raw header values in order of appearance: topmost (= most recently
    // stamped by the receiving MTA) first.
    let headers: Vec<&str> = parsed
        .headers_raw()
        .filter(|(name, _)| name.eq_ignore_ascii_case("Authentication-Results"))
        .map(|(_, value)| value)
        .collect();

    if headers.is_empty() {
        return MailAuthCheck {
            passed: false,
            detail: "no Authentication-Results header present (is the MTA stamping them?)"
                .to_string(),
        };
    }

    let topmost = headers[0];
    if let Some(id) = &config.authserv_id {
        if !authserv_id_of(topmost).eq_ignore_ascii_case(id.trim()) {
            return MailAuthCheck {
                passed: false,
                detail: format!(
                    "topmost Authentication-Results header is not from trusted authserv-id {:?} (found: {:?})",
                    id,
                    authserv_id_of(topmost),
                ),
            };
        }
    }

    let Some(from_domain) = from_domain(parsed) else {
        return MailAuthCheck {
            passed: false,
            detail: "message has no usable From address".to_string(),
        };
    };

    match aligned_pass(topmost, &from_domain) {
        Some(method) => MailAuthCheck {
            passed: true,
            detail: format!(
                "{method} aligned with {from_domain}, stamped by {}",
                authserv_id_of(topmost)
            ),
        },
        None => MailAuthCheck {
            passed: false,
            detail: format!(
                "no passing spf/dkim/dmarc result aligned with From domain {from_domain:?} in: {:?}",
                truncate(topmost, 200),
            ),
        },
    }
}

/// Lowercased domain of the first `From` address.
fn from_domain(parsed: &Message<'_>) -> Option<String> {
    let address = parsed.from()?.first()?.address()?;
    domain_of(address)
}

/// Domain part of an address or a bare domain, lowercased, without a trailing dot.
fn domain_of(value: &str) -> Option<String> {
    let domain = value
        .trim()
        .trim_matches(|c| c == '<' || c == '>' || c == '"')
        .rsplit('@')
        .next()?
        .trim_end_matches('.')
        .to_lowercase();
    let valid = !domain.is_empty()
        && domain.contains('.')
        && domain
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    valid.then_some(domain)
}

/// Relaxed alignment: the same domain, or one a subdomain of the other.
fn aligned(candidate: &str, from_domain: &str) -> bool {
    candidate == from_domain
        || from_domain.ends_with(&format!(".{candidate}"))
        || candidate.ends_with(&format!(".{from_domain}"))
}

/// The first method in the header whose result is `pass` and whose identity is aligned with
/// `from_domain`. Each `;`-separated entry is read as `method=result` followed by its own
/// `ptype.property=value` pairs, so text inside a property value (say an envelope sender
/// named `dkim=pass@evil.tld`) is never taken for a result.
fn aligned_pass(header: &str, from_domain: &str) -> Option<&'static str> {
    for entry in strip_comments(header).split(';').skip(1) {
        let mut tokens = entry.split_whitespace();
        let Some((method, result)) = tokens.next().and_then(|t| t.split_once('=')) else {
            continue;
        };
        if !result.eq_ignore_ascii_case("pass") {
            continue;
        }
        let (name, property): (&'static str, &str) = match method.to_ascii_lowercase().as_str() {
            "dmarc" => ("dmarc", "header.from"),
            "dkim" => ("dkim", "header.d"),
            "spf" => ("spf", "smtp.mailfrom"),
            _ => continue,
        };
        let identity = tokens
            .filter_map(|t| t.split_once('='))
            .find(|(key, _)| key.eq_ignore_ascii_case(property))
            .and_then(|(_, value)| domain_of(value));
        if identity.is_some_and(|domain| aligned(&domain, from_domain)) {
            return Some(name);
        }
    }
    None
}

/// Drops RFC 5322 comments (`(...)`, nestable), which MTAs put after a result.
fn strip_comments(value: &str) -> String {
    let mut depth = 0usize;
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '(' => depth += 1,
            ')' if depth > 0 => {
                depth -= 1;
                out.push(' ');
            }
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

/// The authserv-id is the first token of the header value, before the first
/// `;` (e.g. `mx.example.com; spf=pass ...`).
fn authserv_id_of(value: &str) -> &str {
    value
        .split(';')
        .next()
        .unwrap_or("")
        .split_whitespace()
        .next()
        .unwrap_or("")
}

fn truncate(value: &str, max: usize) -> String {
    let trimmed = value.trim();
    if trimmed.len() <= max {
        trimmed.to_string()
    } else {
        let mut end = max;
        while !trimmed.is_char_boundary(end) {
            end -= 1;
        }
        format!("{}…", &trimmed[..end])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mail_parser::MessageParser;

    fn config(require: bool, authserv_id: Option<&str>) -> MailAuthConfig {
        MailAuthConfig {
            require_auth_results: require,
            authserv_id: authserv_id.map(ToString::to_string),
        }
    }

    fn parse(raw: &str) -> Message<'_> {
        MessageParser::default().parse(raw.as_bytes()).unwrap()
    }

    const BODY: &str = "Subject: test\r\nFrom: els.112@cgdis.lu\r\n\r\nbody";

    #[test]
    fn disabled_check_always_passes() {
        let msg = parse(BODY);
        assert!(verify_authentication_results(&msg, &config(false, None)).passed);
    }

    #[test]
    fn missing_header_fails() {
        let msg = parse(BODY);
        assert!(!verify_authentication_results(&msg, &config(true, None)).passed);
    }

    fn passes(header: &str, authserv_id: Option<&str>) -> bool {
        let raw = format!("{header}\r\n{BODY}");
        let msg = parse(&raw);
        verify_authentication_results(&msg, &config(true, authserv_id)).passed
    }

    #[test]
    fn aligned_results_pass() {
        assert!(passes(
            "Authentication-Results: mx.oscar.local;\r\n\tspf=pass smtp.mailfrom=cgdis.lu;\r\n\tdkim=pass header.d=cgdis.lu",
            None
        ));
        assert!(passes(
            "Authentication-Results: mx.oscar.local; dmarc=pass (p=REJECT sp=REJECT) header.from=cgdis.lu",
            Some("mx.oscar.local")
        ));
        assert!(passes(
            "Authentication-Results: mx.oscar.local; dkim=pass (2048-bit key) header.d=mail.cgdis.lu header.s=s1",
            None
        ));
        assert!(passes(
            "Authentication-Results: mx.oscar.local; spf=pass smtp.mailfrom=bounce@cgdis.lu",
            None
        ));
    }

    #[test]
    fn failing_results_are_rejected() {
        assert!(!passes(
            "Authentication-Results: mx.oscar.local; spf=fail smtp.mailfrom=evil.com; dkim=none",
            None
        ));
    }

    /// The attacker passes SPF and DKIM for a domain of their own and forges `From`.
    #[test]
    fn pass_for_another_domain_is_rejected() {
        assert!(!passes(
            "Authentication-Results: mx.oscar.local; spf=pass smtp.mailfrom=evil.tld; dkim=pass header.d=evil.tld; dmarc=fail header.from=cgdis.lu",
            None
        ));
        assert!(!passes(
            "Authentication-Results: mx.oscar.local; dkim=pass header.d=notcgdis.lu",
            None
        ));
        // A pass without the identity it was evaluated for proves nothing.
        assert!(!passes(
            "Authentication-Results: mx.oscar.local; spf=pass",
            None
        ));
    }

    /// `=` is legal in a local part, so the MTA's own header can contain "dkim=pass".
    #[test]
    fn result_text_inside_a_property_value_is_not_a_result() {
        assert!(!passes(
            "Authentication-Results: mx.oscar.local; spf=fail smtp.mailfrom=dkim=pass@evil.tld",
            None
        ));
        assert!(!passes(
            "Authentication-Results: mx.oscar.local; spf=fail (dmarc=pass header.from=cgdis.lu) smtp.mailfrom=evil.tld",
            None
        ));
    }

    #[test]
    fn forged_header_below_mta_header_is_ignored() {
        // The attacker submitted a message containing a fake passing header;
        // the MTA prepended its own (failing) one above it.
        let forged = "Authentication-Results: mx.oscar.local; spf=fail smtp.mailfrom=evil.com\r\nAuthentication-Results: mx.oscar.local; dmarc=pass header.from=cgdis.lu";
        assert!(!passes(forged, None));
        // Carrying the trusted authserv-id does not make the lower header trusted.
        assert!(!passes(forged, Some("mx.oscar.local")));
    }

    #[test]
    fn authserv_id_mismatch_fails() {
        assert!(!passes(
            "Authentication-Results: attacker.example; dmarc=pass header.from=cgdis.lu",
            Some("mx.oscar.local")
        ));
    }
}
