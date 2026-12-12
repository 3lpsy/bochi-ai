use super::error::Failure;
use axum::body::Bytes;
use futures_util::stream;
use reqwest::multipart;

struct Field {
    name: String,
    filename: Option<String>,
    mime: Option<String>,
    value: Bytes,
}
pub(crate) struct Form(Vec<Field>);
impl Form {
    pub async fn read(raw: Bytes, content_type: &str) -> Result<Self, Failure> {
        let boundary = multer::parse_boundary(content_type)
            .map_err(|_| Failure::invalid("invalid multipart boundary"))?;
        let mut form = multer::Multipart::new(
            stream::once(async { Ok::<_, std::io::Error>(raw) }),
            boundary,
        );
        let mut fields = Vec::new();
        while let Some(item) = form
            .next_field()
            .await
            .map_err(|_| Failure::invalid("invalid multipart body"))?
        {
            let name = item
                .name()
                .filter(|s| s.len() <= 128 && !s.chars().any(char::is_control))
                .ok_or(Failure::invalid("invalid multipart field name"))?
                .to_owned();
            if fields.len() >= 128
                || name == "model" && fields.iter().any(|f: &Field| f.name == "model")
            {
                return Err(Failure::invalid("invalid multipart fields"));
            }
            let filename = item.file_name().map(str::to_string);
            let mime = item.content_type().map(ToString::to_string);
            if filename
                .as_ref()
                .is_some_and(|s| s.len() > 255 || s.chars().any(char::is_control))
            {
                return Err(Failure::invalid("invalid uploaded filename"));
            }
            let value = item
                .bytes()
                .await
                .map_err(|_| Failure::invalid("invalid multipart data"))?;
            if name == "model"
                && !std::str::from_utf8(&value).is_ok_and(bochi_ai_wire_meta::is_valid_id)
            {
                return Err(Failure::invalid("invalid model alias"));
            }
            fields.push(Field {
                name,
                filename,
                mime,
                value,
            })
        }
        Ok(Self(fields))
    }
    pub fn model(&self) -> Option<&str> {
        self.0
            .iter()
            .find(|f| f.name == "model")
            .and_then(|f| std::str::from_utf8(&f.value).ok())
    }
    pub fn is_remote_state_required(&self) -> bool {
        self.0
            .iter()
            .any(|f| crate::remote_resources::is_reference_field(&f.name))
    }
    #[cfg(test)]
    pub fn size(&self) -> u64 {
        self.0.iter().map(|f| f.value.len() as u64).sum()
    }
    pub fn set_model(&mut self, model: &str) {
        if let Some(f) = self.0.iter_mut().find(|f| f.name == "model") {
            f.value = Bytes::copy_from_slice(model.as_bytes());
        } else {
            self.0.push(Field {
                name: "model".into(),
                filename: None,
                mime: None,
                value: Bytes::copy_from_slice(model.as_bytes()),
            });
        }
    }
    pub fn build(&self) -> multipart::Form {
        self.0.iter().fold(multipart::Form::new(), |form, f| {
            let mut part =
                multipart::Part::stream_with_length(f.value.clone(), f.value.len() as u64);
            if let Some(file) = &f.filename {
                part = part.file_name(file.clone())
            }
            if let Some(mime) = &f.mime {
                part = part.mime_str(mime).expect("multer parsed the MIME type")
            }
            form.part(f.name.clone(), part)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Form;
    use axum::body::Bytes;

    #[tokio::test]
    async fn set_model_appends_when_absent_and_replaces_when_present() {
        let raw = Bytes::from_static(
            b"--b\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.wav\"\r\n\r\nhi\r\n--b--\r\n",
        );
        let mut form = Form::read(raw, "multipart/form-data; boundary=b")
            .await
            .ok()
            .unwrap();
        assert_eq!(form.model(), None);
        form.set_model("whisper-large");
        assert_eq!(form.model(), Some("whisper-large"));
        form.set_model("whisper-v3");
        assert_eq!(form.model(), Some("whisper-v3"));
    }
}
