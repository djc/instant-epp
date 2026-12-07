//! Types for EPP domain transfer request

use instant_xml::{FromXml, ToXml};
use jiff::Timestamp;

use super::{DomainAuthInfo, Period, XMLNS};
use crate::common::{NoExtension, EPP_XMLNS};
use crate::request::{Command, Transaction};

impl Transaction<NoExtension> for DomainTransfer<'_> {}

impl Command for DomainTransfer<'_> {
    type Response = TransferData;
    const COMMAND: &'static str = "transfer";
}

impl<'a> DomainTransfer<'a> {
    pub fn new(name: &'a str, period: Option<Period>, auth_password: &'a str) -> Self {
        Self::build(
            "request",
            name,
            period,
            Some(DomainAuthInfo::new(auth_password)),
        )
    }

    pub fn query(name: &'a str, auth_password: &'a str) -> Self {
        Self::build(
            "query",
            name,
            None,
            Some(DomainAuthInfo::new(auth_password)),
        )
    }

    pub fn approve(name: &'a str) -> Self {
        Self::build("approve", name, None, None)
    }

    pub fn reject(name: &'a str) -> Self {
        Self::build("reject", name, None, None)
    }

    pub fn cancel(name: &'a str) -> Self {
        Self::build("cancel", name, None, None)
    }

    fn build(
        operation: &'a str,
        name: &'a str,
        period: Option<Period>,
        auth_info: Option<DomainAuthInfo<'a>>,
    ) -> Self {
        Self {
            operation,
            domain: DomainTransferReqData {
                name,
                period,
                auth_info,
            },
        }
    }
}

// Request

/// Type for elements under the domain `<transfer>` tag
#[derive(Debug, ToXml)]
#[xml(rename = "transfer", ns(XMLNS))]
pub struct DomainTransferReqData<'a> {
    /// The name of the domain under transfer
    name: &'a str,
    /// The period of renewal upon a successful transfer
    /// Only applicable in case of a transfer request
    period: Option<Period>,
    /// The authInfo for the domain under transfer
    /// Only applicable to domain transfer and domain transfer query requests
    #[xml(rename = "authInfo")]
    auth_info: Option<DomainAuthInfo<'a>>,
}

#[derive(Debug, ToXml)]
#[xml(rename = "transfer", ns(EPP_XMLNS))]
/// Type for EPP XML `<transfer>` command for domains
pub struct DomainTransfer<'a> {
    /// The transfer operation to perform indicated by the 'op' attr
    /// The values are one of transfer or query
    #[xml(rename = "op", attribute)]
    operation: &'a str,
    /// The data under the `<transfer>` tag in the transfer request
    domain: DomainTransferReqData<'a>,
}

// Response

/// Type that represents the `<trnData>` tag for domain transfer response
#[derive(Debug, FromXml)]
#[xml(rename = "trnData", ns(XMLNS))]
pub struct TransferData {
    /// The domain name
    pub name: String,
    /// The domain transfer status
    #[xml(rename = "trStatus")]
    pub transfer_status: String,
    /// The epp user who requested the transfer
    #[xml(rename = "reID")]
    pub requester_id: String,
    /// The transfer rquest date
    #[xml(rename = "reDate")]
    pub requested_at: Timestamp,
    /// The epp user who should acknowledge the transfer request
    #[xml(rename = "acID")]
    pub ack_id: String,
    /// THe date by which the acknowledgment should be made
    #[xml(rename = "acDate")]
    pub ack_by: Timestamp,
    /// The domain expiry date
    #[xml(rename = "exDate")]
    pub expiring_at: Option<Timestamp>,
}

#[cfg(test)]
mod tests {
    use jiff::civil::datetime;
    use jiff::tz::Offset;

    use super::{DomainTransfer, Period};
    use crate::domain::PeriodLength;
    use crate::response::ResultCode;
    use crate::tests::{assert_serialized, response_from_file, CLTRID, SUCCESS_MSG, SVTRID};

    #[test]
    fn request_command() {
        let object = DomainTransfer::new(
            "testing.com",
            Some(Period::Years(PeriodLength::new(1).unwrap())),
            "epP4uthd#v",
        );
        assert_serialized("request/domain/transfer_request.xml", &object);
    }

    #[test]
    fn approve_command() {
        let object = DomainTransfer::approve("testing.com");
        assert_serialized("request/domain/transfer_approve.xml", &object);
    }

    #[test]
    fn reject_command() {
        let object = DomainTransfer::reject("testing.com");
        assert_serialized("request/domain/transfer_reject.xml", &object);
    }

    #[test]
    fn cancel_command() {
        let object = DomainTransfer::cancel("testing.com");
        assert_serialized("request/domain/transfer_cancel.xml", &object);
    }

    #[test]
    fn query_command() {
        let object = DomainTransfer::query("testing.com", "epP4uthd#v");
        assert_serialized("request/domain/transfer_query.xml", &object);
    }

    #[test]
    fn request_response() {
        let object = response_from_file::<DomainTransfer>("response/domain/transfer_request.xml");

        let result = object.res_data().unwrap();

        assert_eq!(
            object.result.code,
            ResultCode::CommandCompletedSuccessfullyActionPending
        );
        assert_eq!(
            object.result.message,
            "Command completed successfully; action pending"
        );
        assert_eq!(result.name, "eppdev-transfer.com");
        assert_eq!(result.transfer_status, "pending");
        assert_eq!(result.requester_id, "eppdev");
        assert_eq!(
            result.requested_at,
            Offset::UTC
                .to_timestamp(datetime(2021, 7, 23, 15, 31, 21, 0))
                .unwrap(),
        );
        assert_eq!(result.ack_id, "ClientY");
        assert_eq!(
            result.ack_by,
            Offset::UTC
                .to_timestamp(datetime(2021, 7, 28, 15, 31, 21, 0))
                .unwrap()
        );
        assert_eq!(
            result.expiring_at,
            Offset::UTC
                .to_timestamp(datetime(2022, 7, 2, 14, 53, 19, 0))
                .ok(),
        );
        assert_eq!(*object.tr_ids.client_tr_id.as_ref().unwrap(), CLTRID);
        assert_eq!(object.tr_ids.server_tr_id, SVTRID);
    }

    #[test]
    fn approve_response() {
        let object = response_from_file::<DomainTransfer>("response/domain/transfer_approve.xml");

        assert_eq!(object.result.code, ResultCode::CommandCompletedSuccessfully);
        assert_eq!(object.result.message, SUCCESS_MSG);
        assert_eq!(object.tr_ids.client_tr_id.unwrap(), CLTRID);
        assert_eq!(object.tr_ids.server_tr_id, SVTRID);
    }

    #[test]
    fn reject_response() {
        let object = response_from_file::<DomainTransfer>("response/domain/transfer_reject.xml");

        assert_eq!(object.result.code, ResultCode::CommandCompletedSuccessfully);
        assert_eq!(object.result.message, SUCCESS_MSG);
        assert_eq!(object.tr_ids.client_tr_id.unwrap(), CLTRID);
        assert_eq!(object.tr_ids.server_tr_id, SVTRID);
    }

    #[test]
    fn cancel_response() {
        let object = response_from_file::<DomainTransfer>("response/domain/transfer_cancel.xml");

        assert_eq!(object.result.code, ResultCode::CommandCompletedSuccessfully);
        assert_eq!(object.result.message, SUCCESS_MSG);
        assert_eq!(object.tr_ids.client_tr_id.unwrap(), CLTRID);
        assert_eq!(object.tr_ids.server_tr_id, SVTRID);
    }

    #[test]
    fn query_response() {
        let object = response_from_file::<DomainTransfer>("response/domain/transfer_query.xml");

        let result = object.res_data().unwrap();

        assert_eq!(object.result.code, ResultCode::CommandCompletedSuccessfully);
        assert_eq!(object.result.message, SUCCESS_MSG);
        assert_eq!(result.name, "eppdev-transfer.com");
        assert_eq!(result.transfer_status, "pending");
        assert_eq!(result.requester_id, "eppdev");
        assert_eq!(
            result.requested_at,
            Offset::UTC
                .to_timestamp(datetime(2021, 7, 23, 15, 31, 21, 0))
                .unwrap()
        );
        assert_eq!(result.ack_id, "ClientY");
        assert_eq!(
            result.ack_by,
            Offset::UTC
                .to_timestamp(datetime(2021, 7, 28, 15, 31, 21, 0))
                .unwrap()
        );
        assert_eq!(
            result.expiring_at,
            Offset::UTC
                .to_timestamp(datetime(2022, 7, 2, 14, 53, 19, 0))
                .ok()
        );
        assert_eq!(object.tr_ids.client_tr_id.unwrap(), CLTRID);
        assert_eq!(object.tr_ids.server_tr_id, SVTRID);
    }
}
