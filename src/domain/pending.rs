//! Types for the domain pending action notification (`<domain:panData>`)
//!
//! As described in [RFC 5731 section 3.3](https://www.rfc-editor.org/rfc/rfc5731#section-3.3).
//! A server that reviews a transform command offline (for example a `<create>` that answered
//! with result code 1001) reports the outcome later through a poll message carrying this data.

use instant_xml::FromXml;
use jiff::Timestamp;

use super::XMLNS;
use crate::common::EPP_XMLNS;

/// Type that represents the `<panData>` tag in a domain poll message
#[derive(Debug, FromXml)]
#[xml(rename = "panData", ns(XMLNS))]
pub struct PendingActionData {
    /// The domain name and the outcome of the pending action
    pub name: PendingActionName,
    /// The transaction identifiers of the command that started the pending action
    #[xml(rename = "paTRID")]
    pub tr_ids: PendingActionTrId,
    /// When the review of the pending action was completed
    #[xml(rename = "paDate")]
    pub date: Timestamp,
}

/// Type that represents the `<name>` tag in `<panData>`
#[derive(Debug, FromXml)]
#[xml(rename = "name", ns(XMLNS))]
pub struct PendingActionName {
    /// `true` if the action was approved and completed, `false` if it was denied and not taken
    #[xml(attribute, rename = "paResult")]
    pub result: bool,
    /// The fully qualified domain name
    #[xml(direct)]
    pub name: String,
}

/// Type that represents the `<paTRID>` tag in `<panData>`
///
/// Its children are in the EPP namespace, as defined by `epp:trIDType`.
#[derive(Debug, FromXml)]
#[xml(rename = "paTRID", ns(XMLNS))]
pub struct PendingActionTrId {
    /// The client transaction ID of the original command, if the client sent one
    #[xml(rename = "clTRID", ns(EPP_XMLNS))]
    pub client_tr_id: Option<String>,
    /// The server transaction ID returned for the original command
    #[xml(rename = "svTRID", ns(EPP_XMLNS))]
    pub server_tr_id: String,
}

#[cfg(test)]
mod tests {
    use jiff::civil::datetime;
    use jiff::tz::Offset;

    use crate::poll::{Poll, PollData};
    use crate::response::ResultCode;
    use crate::tests::{response_from_file, CLTRID, SVTRID};

    #[test]
    fn pending_action_approved() {
        let object = response_from_file::<Poll>("response/poll/poll_domain_pan_approved.xml");
        let msg = object.message_queue().unwrap();

        assert_eq!(
            object.result.code,
            ResultCode::CommandCompletedSuccessfullyAckToDequeue
        );
        assert_eq!(msg.count, 5);
        assert_eq!(msg.id, "12345");
        assert_eq!(
            msg.message.as_ref().unwrap().text,
            "Pending action completed successfully."
        );

        let Some(PollData::DomainPendingAction(pan)) = object.res_data() else {
            panic!("expected PendingActionData");
        };
        assert_eq!(pan.name.name, "example.com");
        assert!(pan.name.result);
        assert_eq!(pan.tr_ids.client_tr_id.as_deref(), Some("ABC-12345"));
        assert_eq!(pan.tr_ids.server_tr_id, "54321-XYZ");
        assert_eq!(
            pan.date,
            Offset::UTC
                .to_timestamp(datetime(1999, 4, 4, 22, 0, 0, 0))
                .unwrap()
        );

        assert_eq!(object.tr_ids.client_tr_id.unwrap(), CLTRID);
        assert_eq!(object.tr_ids.server_tr_id, SVTRID);
    }

    #[test]
    fn pending_action_denied_without_cltrid() {
        let object = response_from_file::<Poll>("response/poll/poll_domain_pan_denied.xml");

        let Some(PollData::DomainPendingAction(pan)) = object.res_data() else {
            panic!("expected PendingActionData");
        };
        assert_eq!(pan.name.name, "example.net");
        assert!(!pan.name.result);
        assert_eq!(pan.tr_ids.client_tr_id, None);
        assert_eq!(pan.tr_ids.server_tr_id, "54321-XYZ");
        assert_eq!(
            pan.date,
            Offset::UTC
                .to_timestamp(datetime(2021, 7, 23, 19, 12, 43, 0))
                .unwrap()
        );
    }
}
