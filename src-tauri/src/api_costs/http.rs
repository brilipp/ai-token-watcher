use crate::error::Error;
use reqwest::{
    Client, RequestBuilder, StatusCode,
    header::{AUTHORIZATION, HeaderValue},
    redirect::Policy,
};
use serde::de::DeserializeOwned;
use std::time::Duration;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Never contains response bodies, because providers may repeat parts of the key in them.
#[derive(Debug)]
pub enum RequestError {
    InvalidKey,
    Status(StatusCode),
    Connection,
    Timeout,
    UnexpectedResponse,
}

impl From<RequestError> for Error {
    fn from(error: RequestError) -> Self {
        match error {
            RequestError::InvalidKey
            | RequestError::Status(StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) => {
                Self::KeyRejected
            }
            RequestError::Status(status) => Self::ApiFailed(format!("HTTP {status}")),
            RequestError::Connection => Self::ApiFailed("connection failed".into()),
            RequestError::Timeout => Self::ApiFailed("timeout".into()),
            RequestError::UnexpectedResponse => Self::ApiFailed("unexpected response".into()),
        }
    }
}

pub struct ApiClient {
    client: Client,
    base_url: String,
    authorization: HeaderValue,
}

impl ApiClient {
    pub fn new(base_url: &str, key: &str) -> Result<Self, RequestError> {
        Self::build(base_url, key, true)
    }

    #[cfg(test)]
    pub fn insecure(base_url: &str, key: &str) -> Self {
        Self::build(base_url, key, false).unwrap()
    }

    fn build(base_url: &str, key: &str, https_only: bool) -> Result<Self, RequestError> {
        let mut authorization = HeaderValue::from_str(&format!("Bearer {key}"))
            .map_err(|_| RequestError::InvalidKey)?;
        authorization.set_sensitive(true);
        let client = Client::builder()
            .https_only(https_only)
            .redirect(Policy::none())
            .timeout(REQUEST_TIMEOUT)
            .build()
            .map_err(|_| RequestError::Connection)?;
        Ok(Self {
            client,
            base_url: base_url.to_owned(),
            authorization,
        })
    }

    pub fn get(&self, path: &str) -> RequestBuilder {
        self.client.get(format!("{}{path}", self.base_url))
    }

    pub fn post(&self, path: &str) -> RequestBuilder {
        self.client.post(format!("{}{path}", self.base_url))
    }

    pub async fn send<T: DeserializeOwned>(
        &self,
        request: RequestBuilder,
    ) -> Result<T, RequestError> {
        let response = request
            .header(AUTHORIZATION, self.authorization.clone())
            .send()
            .await
            .map_err(connection_error)?;
        if !response.status().is_success() {
            return Err(RequestError::Status(response.status()));
        }
        response.json().await.map_err(|error| {
            if error.is_decode() {
                RequestError::UnexpectedResponse
            } else {
                connection_error(error)
            }
        })
    }
}

fn connection_error(error: reqwest::Error) -> RequestError {
    if error.is_timeout() {
        RequestError::Timeout
    } else {
        RequestError::Connection
    }
}

#[cfg(test)]
pub mod test_server {
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
        task::JoinHandle,
    };

    /// Answers one request per response and returns the raw requests.
    pub async fn serve(responses: Vec<(&str, String)>) -> (String, JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        let responses: Vec<String> = responses
            .into_iter()
            .map(|(head, body)| {
                format!(
                    "HTTP/1.1 {head}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                )
            })
            .collect();
        let requests = tokio::spawn(async move {
            let mut requests = Vec::new();
            for response in responses {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buffer = vec![0; 16 * 1024];
                let length = stream.read(&mut buffer).await.unwrap();
                requests.push(String::from_utf8_lossy(&buffer[..length]).into_owned());
                stream.write_all(response.as_bytes()).await.unwrap();
            }
            requests
        });
        (base_url, requests)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::time::Duration;
    use tokio::{net::TcpListener, time::timeout};

    const KEY: &str = "secret-test-key";

    #[tokio::test]
    async fn errors_never_contain_the_key_or_the_response() {
        for status in ["400 Bad Request", "401 Unauthorized", "500 Server Error"] {
            let body = json!({ "error": format!("Incorrect API key: {KEY}") }).to_string();
            let (base_url, requests) = test_server::serve(vec![(status, body)]).await;
            let client = ApiClient::insecure(&base_url, KEY);

            let result = client.send::<Value>(client.get("/costs")).await;

            let error = Error::from(result.unwrap_err());
            assert!(!serde_json::to_string(&error).unwrap().contains(KEY));
            assert!(!format!("{error:?}").contains(KEY));
            assert!(requests.await.unwrap()[0].contains(&format!("Bearer {KEY}")));
        }
    }

    #[tokio::test]
    async fn malformed_responses_are_not_quoted() {
        let (base_url, _) = test_server::serve(vec![("200 OK", format!("\"{KEY}\""))]).await;
        let client = ApiClient::insecure(&base_url, KEY);

        let result = client.send::<Vec<i64>>(client.get("/costs")).await;

        assert!(matches!(result, Err(RequestError::UnexpectedResponse)));
    }

    #[tokio::test]
    async fn does_not_follow_redirects() {
        let target = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let head = format!(
            "302 Found\r\nlocation: http://{}/",
            target.local_addr().unwrap()
        );
        let (base_url, _) = test_server::serve(vec![(&head, String::new())]).await;
        let client = ApiClient::insecure(&base_url, KEY);

        let result = client.send::<Value>(client.get("/costs")).await;

        assert!(matches!(
            result,
            Err(RequestError::Status(StatusCode::FOUND))
        ));
        assert!(
            timeout(Duration::from_millis(50), target.accept())
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn refuses_unencrypted_connections() {
        let target = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base_url = format!("http://{}", target.local_addr().unwrap());
        let client = ApiClient::new(&base_url, KEY).unwrap();

        assert!(client.send::<Value>(client.get("/costs")).await.is_err());
        assert!(
            timeout(Duration::from_millis(50), target.accept())
                .await
                .is_err()
        );
    }

    #[test]
    fn hides_the_key_in_debug_output() {
        let client = ApiClient::new("https://example.com", KEY).unwrap();
        let request = client
            .get("/costs")
            .header(AUTHORIZATION, client.authorization.clone());

        assert!(!format!("{request:?}").contains(KEY));
    }
}
