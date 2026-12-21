use percent_encoding::percent_decode_str;
use std::{fs, io, path::Path};
use tiny_http::{Header, Method, Request, Response, Server};

pub fn run(root: &Path, port: u16) -> Result<(), Box<dyn std::error::Error>> {
    let root = root.canonicalize()?;
    let server = Server::http(("127.0.0.1", port)).map_err(io::Error::other)?;
    let address = server.server_addr().to_string();
    println!("Preview: http://{address}/ (Ctrl+C to stop)");
    for request in server.incoming_requests() {
        if let Err(error) = respond(request, &root, &address) {
            eprintln!("Preview: {error}");
        }
    }
    Ok(())
}

fn respond(request: Request, root: &Path, address: &str) -> io::Result<()> {
    let host = request.headers().iter().find(|h| h.field.equiv("Host"));
    let localhost = address.replace("127.0.0.1", "localhost");
    if !host.is_some_and(|h| h.value.as_str() == address || h.value.as_str() == localhost) {
        return request.respond(Response::empty(403));
    }
    if !matches!(request.method(), Method::Get | Method::Head) {
        return request.respond(Response::empty(405));
    }
    let raw = request.url().split('?').next().unwrap_or_default();
    let Ok(path) = percent_decode_str(raw).decode_utf8() else {
        return request.respond(Response::empty(400));
    };
    if !path.starts_with('/')
        || path.contains(['\\', '\0'])
        || path.split('/').any(|s| matches!(s, "." | ".."))
    {
        return request.respond(Response::empty(400));
    }
    let mut target = root.join(path.trim_start_matches('/'));
    if target.is_dir() {
        if !raw.ends_with('/') {
            let mut location = format!("/{}/", raw.trim_start_matches('/'));
            if let Some((_, query)) = request.url().split_once('?') {
                location.push('?');
                location.push_str(query);
            }
            let Ok(header) = Header::from_bytes("Location", location) else {
                return request.respond(Response::empty(400));
            };
            return request.respond(Response::empty(308).with_header(header));
        }
        target.push("index.html");
    }
    let (file, status) = match target.canonicalize() {
        Ok(path) if path.starts_with(root) && path.is_file() => (path, 200),
        _ => (root.join("404.html"), 404),
    };
    let mime = mime_guess::from_path(&file).first_or_octet_stream();
    request.respond(
        Response::from_file(fs::File::open(file)?)
            .with_status_code(status)
            .with_header(Header::from_bytes("Content-Type", mime.as_ref()).unwrap())
            .with_header(Header::from_bytes("Cache-Control", "no-store").unwrap()),
    )
}
