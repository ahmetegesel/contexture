//! The TypeScript symbol and CALLS extractor, ported from the compiler API
//! extractor at `extractors/ts/extract-ts.ts`. The compiler API's extractor is
//! the oracle: every symbol field and every edge must equal its reference
//! JSONL, on the 61-file corpus and on the edge-case fixtures.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use oxc_ast::ast::{
    ArrowFunctionExpression, BindingPattern, CallExpression, Class, ClassElement, Comment,
    Declaration, ExportDefaultDeclarationKind, Expression, FormalParameters, Function,
    FunctionBody, MethodDefinitionKind, ObjectExpression, ObjectPropertyKind, PropertyKey,
    Statement, TSEnumDeclaration, TSInterfaceDeclaration, TSThisParameter, TSTypeAliasDeclaration,
    TSTypeAnnotation, VariableDeclaration,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::{GetSpan, Span};

use crate::model::{Edge, Symbol};
use crate::parse::{with_program, ParseError};

/// One file's extracted records, in source order.
#[derive(Debug, Clone, Default)]
pub struct ExtractedFile {
    pub symbols: Vec<Symbol>,
    pub edges: Vec<Edge>,
}

/// Extract one file's symbols and edges, with file paths relative to `root`.
pub fn extract_file(path: &Path, root: &Path) -> Result<ExtractedFile, ParseError> {
    let source = fs::read_to_string(path).map_err(|error| ParseError {
        message: format!("{}: {error}", path.display()),
    })?;
    let rel_file = relative_path(root, path);
    with_program(path, &source, |program| {
        let mut extract = Extract {
            src: &source,
            rel_file: &rel_file,
            comments: program.comments.as_slice(),
            symbols: Vec::new(),
            edges: Vec::new(),
            edge_keys: HashSet::new(),
        };
        for statement in &program.body {
            extract.statement(statement);
        }
        ExtractedFile {
            symbols: extract.symbols,
            edges: extract.edges,
        }
    })
}

/// Extract a list of files in order.
pub fn extract_files(
    files: &[std::path::PathBuf],
    root: &Path,
) -> Result<ExtractedFile, ParseError> {
    let mut all = ExtractedFile::default();
    for file in files {
        let one = extract_file(file, root)?;
        all.symbols.extend(one.symbols);
        all.edges.extend(one.edges);
    }
    Ok(all)
}

/// The path relative to the repository root, spelled with forward slashes.
pub fn relative_path(root: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    rel.to_string_lossy().replace('\\', "/")
}

struct Extract<'a> {
    src: &'a str,
    rel_file: &'a str,
    comments: &'a [Comment],
    symbols: Vec<Symbol>,
    edges: Vec<Edge>,
    edge_keys: HashSet<String>,
}

impl<'a> Extract<'a> {
    fn statement(&mut self, statement: &Statement<'a>) {
        match statement {
            Statement::FunctionDeclaration(function) => {
                self.function_declaration(function, function.span.start)
            }
            Statement::ClassDeclaration(class) => self.class_declaration(class, class.span.start),
            Statement::VariableDeclaration(declaration) => {
                self.variable_declaration(declaration, declaration.span.start)
            }
            Statement::TSTypeAliasDeclaration(alias) => self.type_alias(alias, alias.span.start),
            Statement::TSInterfaceDeclaration(interface) => {
                self.interface(interface, interface.span.start)
            }
            Statement::TSEnumDeclaration(enumeration) => {
                self.enum_declaration(enumeration, enumeration.span.start)
            }
            Statement::ExportNamedDeclaration(export) => {
                if let Some(declaration) = &export.declaration {
                    self.declaration(declaration, export.span.start);
                }
            }
            Statement::ExportDefaultDeclaration(export) => match &export.declaration {
                ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
                    self.function_declaration(function, export.span.start);
                }
                ExportDefaultDeclarationKind::ClassDeclaration(class) => {
                    self.class_declaration(class, export.span.start);
                }
                ExportDefaultDeclarationKind::TSInterfaceDeclaration(interface) => {
                    self.interface(interface, export.span.start);
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn declaration(&mut self, declaration: &Declaration<'a>, node_start: u32) {
        match declaration {
            Declaration::FunctionDeclaration(function) => {
                self.function_declaration(function, node_start)
            }
            Declaration::ClassDeclaration(class) => self.class_declaration(class, node_start),
            Declaration::VariableDeclaration(variable) => {
                self.variable_declaration(variable, node_start)
            }
            Declaration::TSTypeAliasDeclaration(alias) => self.type_alias(alias, node_start),
            Declaration::TSInterfaceDeclaration(interface) => self.interface(interface, node_start),
            Declaration::TSEnumDeclaration(enumeration) => {
                self.enum_declaration(enumeration, node_start)
            }
            _ => {}
        }
    }

    fn function_declaration(&mut self, function: &Function<'a>, node_start: u32) {
        let Some(id) = &function.id else {
            return;
        };
        let name = id.name.to_string();
        let symbol_id = format!("sym:{}:{}", self.rel_file, name);
        self.push_symbol(Symbol {
            id: symbol_id.clone(),
            name: name.clone(),
            qname: name,
            kind: "function".to_string(),
            file: self.rel_file.to_string(),
            line_start: self.line_of(node_start),
            line_end: self.line_of(function.span.end),
            signature: Some(self.signature(
                function.this_param.as_deref(),
                &function.params,
                function.return_type.as_deref(),
            )),
            docstring: self.docstring(node_start),
        });
        if let Some(body) = &function.body {
            let calls = self.body_calls(body);
            self.add_calls(&symbol_id, calls);
        }
    }

    fn class_declaration(&mut self, class: &Class<'a>, wrapper_start: u32) {
        let Some(id) = &class.id else {
            return;
        };
        // The compiler API's node start includes a class decorator, so line_start
        // and the leading comment scan begin at the first decorator.
        let node_start = class.decorators.first().map_or(wrapper_start, |decorator| {
            decorator.span.start.min(wrapper_start)
        });
        let name = id.name.to_string();
        let class_id = format!("sym:{}:{}", self.rel_file, name);
        self.push_symbol(Symbol {
            id: class_id.clone(),
            name: name.clone(),
            qname: name.clone(),
            kind: "class".to_string(),
            file: self.rel_file.to_string(),
            line_start: self.line_of(node_start),
            line_end: self.line_of(class.span.end),
            signature: None,
            docstring: self.docstring(node_start),
        });

        for element in &class.body.body {
            match element {
                ClassElement::MethodDefinition(method) => {
                    if method.kind == MethodDefinitionKind::Constructor {
                        if let Some(body) = &method.value.body {
                            let calls = self.body_calls(body);
                            self.add_calls(&class_id, calls);
                        }
                        continue;
                    }
                    // Accessors are not method declarations in the compiler API's
                    // AST, so the oracle emits no symbol for them.
                    if method.kind != MethodDefinitionKind::Method {
                        continue;
                    }
                    let member_name = self.key_text(&method.key, method.computed);
                    let qname = format!("{name}.{member_name}");
                    let symbol_id = format!("sym:{}:{}", self.rel_file, qname);
                    self.push_symbol(Symbol {
                        id: symbol_id.clone(),
                        name: member_name,
                        qname,
                        kind: "method".to_string(),
                        file: self.rel_file.to_string(),
                        line_start: self.line_of(method.span.start),
                        line_end: self.line_of(method.span.end),
                        signature: Some(self.signature(
                            method.value.this_param.as_deref(),
                            &method.value.params,
                            method.value.return_type.as_deref(),
                        )),
                        docstring: self.docstring(method.span.start),
                    });
                    if let Some(body) = &method.value.body {
                        let calls = self.body_calls(body);
                        self.add_calls(&symbol_id, calls);
                    }
                }
                ClassElement::PropertyDefinition(property) => {
                    let Some(value) = &property.value else {
                        continue;
                    };
                    let function = match value {
                        Expression::ArrowFunctionExpression(arrow) => SignatureTarget::Arrow(arrow),
                        Expression::FunctionExpression(function) => {
                            SignatureTarget::Function(function)
                        }
                        _ => continue,
                    };
                    let member_name = self.key_text(&property.key, property.computed);
                    let qname = format!("{name}.{member_name}");
                    let symbol_id = format!("sym:{}:{}", self.rel_file, qname);
                    let (signature, body) = self.function_signature_and_body(&function);
                    self.push_symbol(Symbol {
                        id: symbol_id.clone(),
                        name: member_name,
                        qname,
                        kind: "method".to_string(),
                        file: self.rel_file.to_string(),
                        line_start: self.line_of(property.span.start),
                        line_end: self.line_of(property.span.end),
                        signature: Some(signature),
                        docstring: self.docstring(property.span.start),
                    });
                    if let Some(body) = body {
                        let calls = self.body_calls(body);
                        self.add_calls(&symbol_id, calls);
                    }
                }
                ClassElement::AccessorProperty(property) => {
                    let Some(value) = &property.value else {
                        continue;
                    };
                    let function = match value {
                        Expression::ArrowFunctionExpression(arrow) => SignatureTarget::Arrow(arrow),
                        Expression::FunctionExpression(function) => {
                            SignatureTarget::Function(function)
                        }
                        _ => continue,
                    };
                    let member_name = self.key_text(&property.key, property.computed);
                    let qname = format!("{name}.{member_name}");
                    let symbol_id = format!("sym:{}:{}", self.rel_file, qname);
                    let (signature, body) = self.function_signature_and_body(&function);
                    self.push_symbol(Symbol {
                        id: symbol_id.clone(),
                        name: member_name,
                        qname,
                        kind: "method".to_string(),
                        file: self.rel_file.to_string(),
                        line_start: self.line_of(property.span.start),
                        line_end: self.line_of(property.span.end),
                        signature: Some(signature),
                        docstring: self.docstring(property.span.start),
                    });
                    if let Some(body) = body {
                        let calls = self.body_calls(body);
                        self.add_calls(&symbol_id, calls);
                    }
                }
                _ => {}
            }
        }
    }

    fn interface(&mut self, interface: &TSInterfaceDeclaration<'a>, node_start: u32) {
        let name = interface.id.name.to_string();
        self.push_symbol(Symbol {
            id: format!("sym:{}:{}", self.rel_file, name),
            name: name.clone(),
            qname: name,
            kind: "interface".to_string(),
            file: self.rel_file.to_string(),
            line_start: self.line_of(node_start),
            line_end: self.line_of(interface.span.end),
            signature: None,
            docstring: self.docstring(node_start),
        });
    }

    fn type_alias(&mut self, alias: &TSTypeAliasDeclaration<'a>, node_start: u32) {
        let name = alias.id.name.to_string();
        let signature = norm(self.text(alias.type_annotation.span()));
        self.push_symbol(Symbol {
            id: format!("sym:{}:{}", self.rel_file, name),
            name: name.clone(),
            qname: name,
            kind: "type_alias".to_string(),
            file: self.rel_file.to_string(),
            line_start: self.line_of(node_start),
            line_end: self.line_of(alias.span.end),
            signature: Some(signature),
            docstring: self.docstring(node_start),
        });
    }

    fn enum_declaration(&mut self, enumeration: &TSEnumDeclaration<'a>, node_start: u32) {
        let name = enumeration.id.name.to_string();
        self.push_symbol(Symbol {
            id: format!("sym:{}:{}", self.rel_file, name),
            name: name.clone(),
            qname: name,
            kind: "constant".to_string(),
            file: self.rel_file.to_string(),
            line_start: self.line_of(node_start),
            line_end: self.line_of(enumeration.span.end),
            signature: None,
            docstring: self.docstring(node_start),
        });
    }

    fn variable_declaration(&mut self, declaration: &VariableDeclaration<'a>, node_start: u32) {
        let is_const = declaration.kind == oxc_ast::ast::VariableDeclarationKind::Const;
        for declarator in &declaration.declarations {
            let BindingPattern::BindingIdentifier(id) = &declarator.id else {
                continue;
            };
            let name = id.name.to_string();
            let docstring = self.docstring(node_start);
            match &declarator.init {
                Some(Expression::ArrowFunctionExpression(arrow)) => {
                    let symbol_id = format!("sym:{}:{}", self.rel_file, name);
                    self.push_symbol(Symbol {
                        id: symbol_id.clone(),
                        name: name.clone(),
                        qname: name,
                        kind: "function".to_string(),
                        file: self.rel_file.to_string(),
                        line_start: self.line_of(declarator.span.start),
                        line_end: self.line_of(declarator.span.end),
                        signature: Some(self.signature(
                            None,
                            &arrow.params,
                            arrow.return_type.as_deref(),
                        )),
                        docstring,
                    });
                    let calls = self.body_calls(&arrow.body);
                    self.add_calls(&symbol_id, calls);
                }
                Some(Expression::FunctionExpression(function)) => {
                    let symbol_id = format!("sym:{}:{}", self.rel_file, name);
                    self.push_symbol(Symbol {
                        id: symbol_id.clone(),
                        name: name.clone(),
                        qname: name,
                        kind: "function".to_string(),
                        file: self.rel_file.to_string(),
                        line_start: self.line_of(declarator.span.start),
                        line_end: self.line_of(declarator.span.end),
                        signature: Some(self.signature(
                            function.this_param.as_deref(),
                            &function.params,
                            function.return_type.as_deref(),
                        )),
                        docstring,
                    });
                    if let Some(body) = &function.body {
                        let calls = self.body_calls(body);
                        self.add_calls(&symbol_id, calls);
                    }
                }
                Some(Expression::ObjectExpression(object)) => {
                    let object_id = format!("sym:{}:{}", self.rel_file, name);
                    self.push_symbol(Symbol {
                        id: object_id,
                        name: name.clone(),
                        qname: name.clone(),
                        kind: if is_const { "constant" } else { "variable" }.to_string(),
                        file: self.rel_file.to_string(),
                        line_start: self.line_of(declarator.span.start),
                        line_end: self.line_of(declarator.span.end),
                        signature: None,
                        docstring: docstring.clone(),
                    });
                    self.object_methods(object, &name);
                }
                _ => {
                    let signature = declarator
                        .type_annotation
                        .as_deref()
                        .map(|annotation| self.signature_text(annotation));
                    self.push_symbol(Symbol {
                        id: format!("sym:{}:{}", self.rel_file, name),
                        name: name.clone(),
                        qname: name,
                        kind: if is_const { "constant" } else { "variable" }.to_string(),
                        file: self.rel_file.to_string(),
                        line_start: self.line_of(declarator.span.start),
                        line_end: self.line_of(declarator.span.end),
                        signature,
                        docstring,
                    });
                }
            }
        }
    }

    fn object_methods(&mut self, object: &ObjectExpression<'a>, object_name: &str) {
        for property in &object.properties {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                continue;
            };
            if property.kind != oxc_ast::ast::PropertyKind::Init {
                continue;
            }
            let value = &property.value;
            let function = match value {
                Expression::ArrowFunctionExpression(arrow) => SignatureTarget::Arrow(arrow),
                Expression::FunctionExpression(function) => SignatureTarget::Function(function),
                _ => continue,
            };
            let member_name = self.key_text(&property.key, property.computed);
            let qname = format!("{object_name}.{member_name}");
            let symbol_id = format!("sym:{}:{}", self.rel_file, qname);
            let (signature, body) = self.function_signature_and_body(&function);
            self.push_symbol(Symbol {
                id: symbol_id.clone(),
                name: member_name,
                qname,
                kind: "method".to_string(),
                file: self.rel_file.to_string(),
                line_start: self.line_of(property.span.start),
                line_end: self.line_of(property.span.end),
                signature: Some(signature),
                docstring: self.docstring(property.span.start),
            });
            if let Some(body) = body {
                let calls = self.body_calls(body);
                self.add_calls(&symbol_id, calls);
            }
        }
    }

    fn push_symbol(&mut self, symbol: Symbol) {
        let edge = Edge {
            source: self.rel_file.to_string(),
            target: symbol.id.clone(),
            kind: "DEFINES".to_string(),
        };
        if self.edge_keys.insert(edge_key(&edge)) {
            self.edges.push(edge);
        }
        self.symbols.push(symbol);
    }

    fn add_calls(&mut self, source: &str, calls: Vec<String>) {
        for target in calls {
            let edge = Edge {
                source: source.to_string(),
                target,
                kind: "CALLS".to_string(),
            };
            if self.edge_keys.insert(edge_key(&edge)) {
                self.edges.push(edge);
            }
        }
    }

    fn body_calls(&self, body: &FunctionBody<'a>) -> Vec<String> {
        let mut calls = Calls {
            src: self.src,
            out: Vec::new(),
        };
        calls.visit_function_body(body);
        calls.out
    }

    fn function_signature_and_body(
        &self,
        target: &SignatureTarget<'a>,
    ) -> (String, Option<&'a FunctionBody<'a>>) {
        match target {
            SignatureTarget::Arrow(arrow) => (
                self.signature(None, &arrow.params, arrow.return_type.as_deref()),
                Some(&arrow.body),
            ),
            SignatureTarget::Function(function) => (
                self.signature(
                    function.this_param.as_deref(),
                    &function.params,
                    function.return_type.as_deref(),
                ),
                function.body.as_deref(),
            ),
        }
    }

    fn signature(
        &self,
        this_param: Option<&TSThisParameter<'a>>,
        params: &FormalParameters<'a>,
        return_type: Option<&TSTypeAnnotation<'a>>,
    ) -> String {
        // The compiler API builds the parameter list from each parameter's own
        // text, joined with ", ", so a trailing comma and trivia between
        // parameters never reach the signature. An explicit this parameter is
        // the first parameter there and keeps its place here.
        let mut parts = Vec::new();
        if let Some(this_param) = this_param {
            parts.push(norm(self.text(this_param.span)));
        }
        parts.extend(
            params
                .items
                .iter()
                .map(|parameter| norm(self.text(parameter.span))),
        );
        if let Some(rest) = &params.rest {
            parts.push(norm(self.text(rest.span)));
        }
        let params = parts.join(", ");
        let params = format!("({params})");
        match return_type {
            Some(annotation) => {
                let return_type = norm(self.text(annotation.type_annotation.span()));
                if return_type.is_empty() {
                    params
                } else {
                    format!("{params} => {return_type}")
                }
            }
            None => params,
        }
    }

    fn signature_text(&self, annotation: &TSTypeAnnotation<'a>) -> String {
        norm(self.text(annotation.type_annotation.span()))
    }

    fn key_text(&self, key: &PropertyKey<'a>, computed: bool) -> String {
        if computed {
            self.computed_key_text(key)
        } else {
            self.text(key.span()).to_string()
        }
    }

    /// A computed name keeps its brackets and the trivia inside them, exactly
    /// as the compiler API's name node text does: `[ key ]` and `[ key /* c */ ]`
    /// are symbol names, not `[key]`.
    fn computed_key_text(&self, key: &PropertyKey<'a>) -> String {
        let span = key.span();
        let open = self.skip_backward_trivia(span.start);
        let close = self.skip_forward_trivia(span.end);
        let start = open.saturating_sub(1) as usize;
        let end = close as usize;
        if self.src.as_bytes().get(start) == Some(&b'[')
            && self.src.as_bytes().get(end) == Some(&b']')
        {
            self.src[start..=end].to_string()
        } else {
            format!("[{}]", self.text(span))
        }
    }

    /// Skip whitespace and comments backwards from `start`, and return the
    /// position just after the first other character (the opening bracket).
    fn skip_backward_trivia(&self, start: u32) -> u32 {
        let mut position = start;
        loop {
            while position > 0 {
                let prefix = &self.src[..position as usize];
                let Some(character) = prefix.chars().next_back() else {
                    break;
                };
                if character.is_whitespace() {
                    position -= character.len_utf8() as u32;
                } else {
                    break;
                }
            }
            let Some(comment) = self
                .comments
                .iter()
                .rev()
                .find(|comment| comment.span.end == position)
            else {
                return position;
            };
            position = comment.span.start;
        }
    }

    /// Skip whitespace and comments forwards from `start`, and return the
    /// position of the first other character (the closing bracket).
    fn skip_forward_trivia(&self, start: u32) -> u32 {
        let mut position = start;
        loop {
            while (position as usize) < self.src.len() {
                let Some(character) = self.src[position as usize..].chars().next() else {
                    break;
                };
                if character.is_whitespace() {
                    position += character.len_utf8() as u32;
                } else {
                    break;
                }
            }
            let Some(comment) = self
                .comments
                .iter()
                .find(|comment| comment.span.start == position)
            else {
                return position;
            };
            position = comment.span.end;
        }
    }

    /// The JSDoc block in the node's leading trivia, flattened to one line.
    fn docstring(&self, start: u32) -> Option<String> {
        let mut boundary = start as usize;
        let mut leading: Vec<&Comment> = Vec::new();
        for comment in self.comments.iter().rev() {
            let comment_start = comment.span.start as usize;
            let comment_end = comment.span.end as usize;
            if comment_end > boundary {
                continue;
            }
            if !self.src[comment_end..boundary]
                .chars()
                .all(char::is_whitespace)
            {
                break;
            }
            leading.push(comment);
            boundary = comment_start;
        }
        for comment in leading {
            let text = &self.src[comment.span.start as usize..comment.span.end as usize];
            if text.starts_with("/**") {
                return jsdoc_text(text);
            }
        }
        None
    }

    fn text(&self, span: Span) -> &'a str {
        &self.src[span.start as usize..(span.end as usize).min(self.src.len())]
    }

    fn line_of(&self, offset: u32) -> u32 {
        // The compiler API's line map counts CRLF, a lone CR, LF, and the
        // Unicode line and paragraph separators as one line break each. A
        // source may carry any of them, so count the same set here.
        let end = (offset as usize).min(self.src.len());
        let mut lines = 1;
        let mut characters = self.src[..end].chars().peekable();
        while let Some(character) = characters.next() {
            match character {
                '\r' => {
                    if characters.peek() == Some(&'\n') {
                        characters.next();
                    }
                    lines += 1;
                }
                '\n' | '\u{2028}' | '\u{2029}' => lines += 1,
                _ => {}
            }
        }
        lines
    }
}

enum SignatureTarget<'a> {
    Arrow(&'a ArrowFunctionExpression<'a>),
    Function(&'a Function<'a>),
}

fn edge_key(edge: &Edge) -> String {
    format!("{}->{}->{}", edge.source, edge.target, edge.kind)
}

fn norm(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn jsdoc_text(comment: &str) -> Option<String> {
    let body = comment.strip_prefix("/**").unwrap_or(comment);
    let body = body.strip_suffix("*/").unwrap_or(body);
    let mut parts: Vec<&str> = Vec::new();
    for line in body.split('\n') {
        let mut text = line.trim_start();
        if let Some(rest) = text.strip_prefix('*') {
            text = rest;
            if let Some(rest) = text.strip_prefix(' ') {
                text = rest;
            }
        }
        let text = text.trim();
        if !text.is_empty() {
            parts.push(text);
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" "))
    }
}

struct Calls<'a> {
    src: &'a str,
    out: Vec<String>,
}

impl<'a> Visit<'a> for Calls<'a> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Some(target) = call_target(&call.callee, self.src) {
            self.out.push(target);
        }
        walk::walk_call_expression(self, call);
    }
}

fn simple_access(expression: &Expression<'_>) -> bool {
    match expression {
        Expression::Identifier(_) | Expression::ThisExpression(_) => true,
        Expression::StaticMemberExpression(member) => simple_access(&member.object),
        Expression::PrivateFieldExpression(member) => simple_access(&member.object),
        _ => false,
    }
}

fn call_target(callee: &Expression<'_>, src: &str) -> Option<String> {
    match callee {
        Expression::Identifier(identifier) => Some(identifier.name.to_string()),
        Expression::StaticMemberExpression(member) => {
            if simple_access(&member.object) {
                Some(
                    text_of(src, member.span)
                        .chars()
                        .filter(|character| !character.is_whitespace())
                        .collect(),
                )
            } else {
                Some(member.property.name.to_string())
            }
        }
        Expression::PrivateFieldExpression(member) => {
            if simple_access(&member.object) {
                Some(
                    text_of(src, member.span)
                        .chars()
                        .filter(|character| !character.is_whitespace())
                        .collect(),
                )
            } else {
                Some(member.field.name.to_string())
            }
        }
        _ => None,
    }
}

fn text_of(src: &str, span: Span) -> &str {
    &src[span.start as usize..(span.end as usize).min(src.len())]
}
