//! Hydrav Language Server - LSP protocol implementation

use std::collections::HashMap;
use std::error::Error;

use lsp_server::{Connection, Message, Notification, Request, Response};
use lsp_types::*;

fn main() -> Result<(), Box<dyn Error + Sync + Send>> {
    let (connection, io_threads) = Connection::stdio();
    let server_capabilities = serde_json::to_value(&ServerCapabilities {
        text_document_sync: Some(TextDocumentSyncCapability::Kind(TextDocumentSyncKind::FULL)),
        hover_provider: Some(HoverProviderCapability::Simple(true)),
        completion_provider: Some(CompletionOptions {
            resolve_provider: Some(false),
            trigger_characters: Some(vec![".".to_string(), "(".to_string()]),
            ..Default::default()
        }),
        definition_provider: Some(OneOf::Left(true)),
        document_formatting_provider: Some(OneOf::Left(true)),
        ..Default::default()
    })?;

    let init_params = connection.initialize(server_capabilities)?;
    let _init_params: InitializeParams = serde_json::from_value(init_params)?;

    eprintln!("Hydrav LSP server initialized");

    let mut server = HydravLsp::new();
    server.run(connection)?;

    io_threads.join()?;
    Ok(())
}
struct HydravLsp {
    documents: HashMap<String, String>,
}

impl HydravLsp {
    fn new() -> Self {
        HydravLsp { documents: HashMap::new() }
    }

    fn run(&mut self, connection: Connection) -> Result<(), Box<dyn Error + Sync + Send>> {
        for msg in &connection.receiver {
            match msg {
                Message::Request(req) => {
                    if connection.handle_shutdown(&req)? {
                        return Ok(());
                    }
                    self.handle_request(&connection, req)?;
                }
                Message::Notification(notif) => {
                    self.handle_notification(&connection, notif)?;
                }
                Message::Response(_) => {}
            }
        }
        Ok(())
    }

    fn handle_request(
        &mut self,
        connection: &Connection,
        req: Request,
    ) -> Result<(), Box<dyn Error + Sync + Send>> {
        match req.method.as_str() {
            "textDocument/hover" => {
                let params: HoverParams = serde_json::from_value(req.params)?;
                let response = self.hover(&params);
                connection.sender.send(Message::Response(Response::new_ok(req.id, response)))?;
            }
            "textDocument/completion" => {
                let params: CompletionParams = serde_json::from_value(req.params)?;
                let response = self.completion(&params);
                connection.sender.send(Message::Response(Response::new_ok(req.id, response)))?;
            }
            "textDocument/definition" => {
                let params: GotoDefinitionParams = serde_json::from_value(req.params)?;
                let response = self.goto_definition(&params);
                connection.sender.send(Message::Response(Response::new_ok(req.id, response)))?;
            }
            "textDocument/formatting" => {
                let params: DocumentFormattingParams = serde_json::from_value(req.params)?;
                let response = self.formatting(&params);
                connection.sender.send(Message::Response(Response::new_ok(req.id, response)))?;
            }
            _ => {
                eprintln!("Unhandled request: {}", req.method);
            }
        }
        Ok(())
    }

    fn handle_notification(
        &mut self,
        connection: &Connection,
        notif: Notification,
    ) -> Result<(), Box<dyn Error + Sync + Send>> {
        match notif.method.as_str() {
            "textDocument/didOpen" => {
                let params: DidOpenTextDocumentParams = serde_json::from_value(notif.params)?;
                let uri = params.text_document.uri.to_string();
                let text = params.text_document.text;
                self.documents.insert(uri.clone(), text.clone());
                self.publish_diagnostics(connection, &uri, &text)?;
            }
            "textDocument/didChange" => {
                let params: DidChangeTextDocumentParams = serde_json::from_value(notif.params)?;
                let uri = params.text_document.uri.to_string();
                if let Some(change) = params.content_changes.first() {
                    let text = change.text.clone();
                    self.documents.insert(uri.clone(), text.clone());
                    self.publish_diagnostics(connection, &uri, &text)?;
                }
            }
            "textDocument/didClose" => {
                let params: DidCloseTextDocumentParams = serde_json::from_value(notif.params)?;
                let uri = params.text_document.uri.to_string();
                self.documents.remove(&uri);
            }
            _ => {}
        }
        Ok(())
    }

    fn publish_diagnostics(
        &self,
        connection: &Connection,
        uri: &str,
        text: &str,
    ) -> Result<(), Box<dyn Error + Sync + Send>> {
        let diagnostics = self.get_diagnostics(text);
        let params = PublishDiagnosticsParams {
            uri: Url::parse(uri)?,
            diagnostics,
            version: None,
        };
        connection.sender.send(Message::Notification(Notification::new(
            "textDocument/publishDiagnostics".to_string(),
            serde_json::to_value(params)?,
        )))?;
        Ok(())
    }

    fn get_diagnostics(&self, text: &str) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();

        // Try to parse
        match hydrav::parser::parse(text) {
            Ok(stmts) => {
                // Try to check
                if let Err(e) = hydrav::check::check(&stmts) {
                    let range = span_to_range(text, e.span);
                    diagnostics.push(Diagnostic {
                        range,
                        severity: Some(DiagnosticSeverity::ERROR),
                        message: e.message,
                        ..Default::default()
                    });
                }
            }
            Err(e) => {
                let range = span_to_range(text, e.span);
                diagnostics.push(Diagnostic {
                    range,
                    severity: Some(DiagnosticSeverity::ERROR),
                    message: e.message,
                    ..Default::default()
                });
            }
        }

        diagnostics
    }

    fn hover(&self, params: &HoverParams) -> Option<Hover> {
        let uri = params.text_document_position_params.text_document.uri.to_string();
        let text = self.documents.get(&uri)?;
        let pos = params.text_document_position_params.position;

        let (word, span) = get_word_at_position(text, pos)?;

        // Check if it's a function call
        if word.starts_with("call ") {
            let func_name = &word[5..]; // Remove "call "
            if let Some(info) = get_function_info(func_name) {
                return Some(Hover {
                    contents: HoverContents::Markup(MarkupContent {
                        kind: MarkupKind::Markdown,
                        value: info,
                    }),
                    range: Some(span_to_range(text, span)),
                });
            }
        }

        // Check if it's a variable
        if word.starts_with("let(") && word.ends_with(")") {
            let var_name = &word[4..word.len()-1];
            return Some(Hover {
                contents: HoverContents::Markup(MarkupContent {
                    kind: MarkupKind::Markdown,
                    value: format!("**Variable**: `{}`", var_name),
                }),
                range: Some(span_to_range(text, span)),
            });
        }

        None
    }

    fn completion(&self, params: &CompletionParams) -> Option<CompletionList> {
        let uri = params.text_document_position.text_document.uri.to_string();
        let text = self.documents.get(&uri)?;
        let pos = params.text_document_position.position;

        let line = text.lines().nth(pos.line as usize)?;
        let prefix = &line[..pos.character as usize];

        let mut items = Vec::new();

        // Completions after "call math."
        if prefix.ends_with("call math.") {
            items.extend(vec![
                completion_item("sqrt", "Square root"),
                completion_item("abs", "Absolute value"),
                completion_item("floor", "Round down"),
                completion_item("ceil", "Round up"),
                completion_item("round", "Round to nearest"),
            ]);
        }

        // Completions after "call text."
        if prefix.ends_with("call text.") {
            items.extend(vec![
                completion_item("upper", "Convert to uppercase"),
                completion_item("lower", "Convert to lowercase"),
                completion_item("trim", "Remove whitespace"),
                completion_item("length", "Get text length"),
            ]);
        }

        // Keywords
        if prefix.ends_with(" ") || prefix.ends_with("\n") || prefix.is_empty() {
            items.extend(vec![
                completion_item("let", "Declare a variable"),
                completion_item("if so", "Start an if block"),
                completion_item("repeat", "Start a repeat loop"),
                completion_item("make", "Define a function"),
                completion_item("show", "Print to output"),
                completion_item("call", "Call a function"),
            ]);
        }

        Some(CompletionList { is_incomplete: false, items })
    }

    fn goto_definition(&self, params: &GotoDefinitionParams) -> Option<GotoDefinitionResponse> {
        let uri = params.text_document_position_params.text_document.uri.to_string();
        let text = self.documents.get(&uri)?;
        let pos = params.text_document_position_params.position;

        let (word, _) = get_word_at_position(text, pos)?;

        // If it's a variable, find where it's defined
        if word.starts_with("let(") && word.ends_with(")") {
            let var_name = &word[4..word.len()-1];
            if let Some(span) = find_variable_definition(text, var_name) {
                let range = span_to_range(text, span);
                return Some(GotoDefinitionResponse::Scalar(Location {
                    uri: Url::parse(&uri).ok()?,
                    range,
                }));
            }
        }

        None
    }

    fn formatting(&self, params: &DocumentFormattingParams) -> Option<Vec<TextEdit>> {
        let uri = params.text_document.uri.to_string();
        let text = self.documents.get(&uri)?;

        match hydrav::formatter::format(text, hydrav::formatter::Style::English) {
            Ok(formatted) => {
                let line_count = text.lines().count();
                Some(vec![TextEdit {
                    range: Range {
                        start: Position { line: 0, character: 0 },
                        end: Position { line: line_count as u32, character: 0 },
                    },
                    new_text: formatted,
                }])
            }
            Err(_) => None,
        }
    }
}

fn span_to_range(text: &str, span: hydrav::diagnostics::Span) -> Range {
    let mut line = 0;
    let mut col = 0;
    let mut start_line = 0;
    let mut start_col = 0;
    let mut end_line = 0;
    let mut end_col = 0;

    for (i, c) in text.char_indices() {
        if i == span.start {
            start_line = line;
            start_col = col;
        }
        if i == span.end {
            end_line = line;
            end_col = col;
            break;
        }
        if c == '\n' {
            line += 1;
            col = 0;
        } else {
            col += 1;
        }
    }

    Range {
        start: Position { line: start_line as u32, character: start_col as u32 },
        end: Position { line: end_line as u32, character: end_col as u32 },
    }
}

fn get_word_at_position(text: &str, pos: Position) -> Option<(String, hydrav::diagnostics::Span)> {
    let line = text.lines().nth(pos.line as usize)?;
    let col = pos.character as usize;

    if col >= line.len() {
        return None;
    }

    let mut start = col;
    let mut end = col;

    // Find word boundaries
    while start > 0 && line.as_bytes()[start - 1].is_ascii_alphanumeric() {
        start -= 1;
    }
    while end < line.len() && line.as_bytes()[end].is_ascii_alphanumeric() {
        end += 1;
    }

    // Look backward for "call" or "let("
    if start >= 5 && &line[start-5..start] == "call " {
        start -= 5;
    }
    if start >= 4 && &line[start-4..start] == "let(" {
        start -= 4;
        // Find the closing paren
        if let Some(close) = line[end..].find(')') {
            end += close + 1;
        }
    }

    let span = hydrav::diagnostics::Span {
        start: text.lines().take(pos.line as usize).map(|l| l.len() + 1).sum::<usize>() + start,
        end: text.lines().take(pos.line as usize).map(|l| l.len() + 1).sum::<usize>() + end,
    };

    Some((line[start..end].to_string(), span))
}

fn get_function_info(name: &str) -> Option<String> {
    let info = match name {
        "math.sqrt" => "**math.sqrt(numb)**\n\nReturns the square root of a number.",
        "math.abs" => "**math.abs(numb)**\n\nReturns the absolute value.",
        "text.upper" => "**text.upper(text)**\n\nConverts text to uppercase.",
        "text.lower" => "**text.lower(text)**\n\nConverts text to lowercase.",
        _ => return None,
    };
    Some(info.to_string())
}

fn find_variable_definition(text: &str, var_name: &str) -> Option<hydrav::diagnostics::Span> {
    let pattern = format!("let({})", var_name);
    let pos = text.find(&pattern)?;
    Some(hydrav::diagnostics::Span {
        start: pos,
        end: pos + pattern.len(),
    })
}

fn completion_item(label: &str, detail: &str) -> CompletionItem {
    CompletionItem {
        label: label.to_string(),
        detail: Some(detail.to_string()),
        kind: Some(CompletionItemKind::KEYWORD),
        ..Default::default()
    }
}