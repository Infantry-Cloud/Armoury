//! Story 3.1 helpers: the `proto/agent/v1` bodies of the enrol and renew calls. The messages come
//! from `agent.proto` at run time, so the tests copy no shape and compile before a message exists.

use prost::Message;
use prost_reflect::{DynamicMessage, Kind, MessageDescriptor, Value};

use super::TestResult;

const PACKAGE: &str = "armoury.agent.v1";

/// The fields of an `IdentityResponse`.
#[derive(Clone, Debug)]
pub struct Identity {
    pub certificate_der: Vec<u8>,
    pub ca_der: Vec<u8>,
    /// Unix seconds.
    pub not_after: i64,
}

pub fn descriptor(name: &str) -> TestResult<MessageDescriptor> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../proto");
    let mut compiler = protox::Compiler::new([root])?;
    compiler.open_file("agent/v1/agent.proto")?;
    compiler
        .descriptor_pool()
        .get_message_by_name(&format!("{PACKAGE}.{name}"))
        .ok_or_else(|| format!("proto/agent/v1/agent.proto has no message {name}").into())
}

/// The message `name` with `fields`, in its wire form.
pub fn encode(name: &str, fields: &[(&str, Value)]) -> TestResult<Vec<u8>> {
    let mut message = DynamicMessage::new(descriptor(name)?);
    for (field, value) in fields {
        message
            .try_set_field_by_name(field, value.clone())
            .map_err(|error| format!("{name}.{field}: {error}"))?;
    }
    Ok(message.encode_to_vec())
}

/// Reads an `IdentityResponse`.
pub fn read_identity(body: &[u8]) -> TestResult<Identity> {
    let message = DynamicMessage::decode(descriptor("IdentityResponse")?, body)?;
    let bytes = |field: &str| -> TestResult<Vec<u8>> {
        let value = message
            .get_field_by_name(field)
            .ok_or_else(|| format!("IdentityResponse has no field {field}"))?;
        let bytes = value
            .as_bytes()
            .ok_or_else(|| format!("IdentityResponse.{field} is not bytes"))?;
        Ok(bytes.to_vec())
    };
    let not_after = message
        .get_field_by_name("not_after")
        .and_then(|value| value.as_i64())
        .ok_or("IdentityResponse.not_after is not an int64 of Unix seconds")?;
    Ok(Identity {
        certificate_der: bytes("certificate_der")?,
        ca_der: bytes("ca_der")?,
        not_after,
    })
}

/// The name of the enum value in `IdentityError.code`.
pub fn error_code(body: &[u8]) -> TestResult<String> {
    let descriptor = descriptor("IdentityError")?;
    let field = descriptor
        .get_field_by_name("code")
        .ok_or("IdentityError has no field code")?;
    let Kind::Enum(codes) = field.kind() else {
        return Err("IdentityError.code is not an enum".into());
    };
    let message = DynamicMessage::decode(descriptor, body)?;
    let number = message
        .get_field(&field)
        .as_enum_number()
        .ok_or("IdentityError.code holds no enum number")?;
    let value = codes
        .get_value(number)
        .ok_or_else(|| format!("IdentityError.code {number} has no name"))?;
    Ok(value.name().to_owned())
}
