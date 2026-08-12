// src/compiler/mod.rs
pub mod lexer;
pub mod parser;
pub mod type_checker;
pub mod codegen;

use std::fs;
use std::path::Path;
use inkwell::context::Context;

pub fn compile_file(file_path: &str, output_name: Option<&str>) -> Result<(), String> {
    let source_code = fs::read_to_string(file_path)
        .map_err(|e| crate::error::report_error("FileSystem", &format!("Could not read file '{}': {}", file_path, e)))?;

    // 1. Front-End Pipeline
    let mut lex = lexer::Lexer::new(&source_code);
    let mut tokens = Vec::new();
    loop {
        let tok = lex.next_token();
        if tok == lexer::token::Token::EOF { break; }
        tokens.push(tok);
    }
    
    let mut ast_parser = parser::Parser::new(tokens);
    let ast = ast_parser.parse().map_err(|e| crate::error::report_error("Parser", &e))?;
    type_checker::validate(&ast).map_err(|e| crate::error::report_error("TypeChecker", &e))?;

    // 2. Code Generation (LLVM IR) for Main File
    let context = Context::create();
    let mut codegen = codegen::CodeGen::new(&context, "metor_module");
    codegen.compile(&ast).map_err(|e| crate::error::report_error("CodeGen", &e))?;

    let main_obj_path = Path::new("metor_temp_main.o");
    codegen.compile_to_object_file(main_obj_path).map_err(|e| crate::error::report_error("NativeTarget", &e))?;

    // Collect object files to link (Main + installed metos_modules dependencies)
    let mut object_files = vec![main_obj_path.to_path_buf()];

    if Path::new("metos_modules").exists() {
        if let Ok(entries) = fs::read_dir("metos_modules") {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) == Some("mtr") {
                    let mod_code = fs::read_to_string(&path).unwrap_or_default();
                    let mut mod_lex = lexer::Lexer::new(&mod_code);
                    let mut mod_tokens = Vec::new();
                    loop {
                        let tok = mod_lex.next_token();
                        if tok == lexer::token::Token::EOF { break; }
                        mod_tokens.push(tok);
                    }
                    let mut mod_parser = parser::Parser::new(mod_tokens);
                    if let Ok(mod_ast) = mod_parser.parse() {
                        // FIXED: Declared as `mut mod_codegen` to allow mutable borrowing
                        let mut mod_codegen = codegen::CodeGen::new(&context, &path.file_stem().unwrap().to_string_lossy());
                        let _ = mod_codegen.compile(&mod_ast);
                        let mod_obj = path.with_extension("o");
                        if mod_codegen.compile_to_object_file(&mod_obj).is_ok() {
                            object_files.push(mod_obj);
                        }
                    }
                }
            }
        }
    }

    // 3. Build the Metor Core Runtime (Sockets + JSON Parsing + AI Tensor Engine)
    let core_c_code = r#"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <arpa/inet.h>

int current_client_socket = 0;
char global_request_body[4096];

// Native Matrix Multiplication Engine for Metor AI Workloads
double* matmul(double* A, double* B, int rows, int cols) {
    double* result = (double*)malloc(rows * cols * sizeof(double));
    for (int i = 0; i < rows; i++) {
        for (int j = 0; j < cols; j++) {
            result[i * cols + j] = 0.0;
            for (int k = 0; k < cols; k++) {
                result[i * cols + j] += A[i * cols + k] * B[k * cols + j];
            }
        }
    }
    return result;
}

// Native JSON Key Extractor for Metor APIs
char* json_get(char* json, char* key) {
    static char result[256];
    memset(result, 0, sizeof(result));
    char search[128];
    sprintf(search, "\"%s\":", key);
    
    char* ptr = strstr(json, search);
    if (!ptr) return "";
    
    ptr += strlen(search);
    while (*ptr == ' ' || *ptr == '\t' || *ptr == '\n' || *ptr == '\r' || *ptr == '"') ptr++;
    
    char* end = ptr;
    if (*(ptr - 1) == '"' || *ptr == '"') {
        end = strchr(ptr, '"');
    } else {
        while (*end && *end != ',' && *end != '}' && *end != '\r' && *end != '\n' && *end != ' ') end++;
    }
    
    if (end) {
        int len = end - ptr;
        if (len > 255) len = 255;
        strncpy(result, ptr, len);
        result[len] = '\0';
    }
    return result;
}

double send_http(char* response) {
    if (current_client_socket != 0) {
        write(current_client_socket, response, strlen(response));
    }
    return 0.0;
}

__attribute__((weak)) double handle_req() {
    send_http("HTTP/1.1 500 OK\r\n\r\nError: handle_req() not defined.");
    return 0.0;
}

double serve(double port_float) {
    int port = (int)port_float;
    int server_fd;
    struct sockaddr_in address;
    int opt = 1;
    
    if ((server_fd = socket(AF_INET, SOCK_STREAM, 0)) == 0) {
        perror("socket failed"); exit(EXIT_FAILURE);
    }
    setsockopt(server_fd, SOL_SOCKET, SO_REUSEADDR | SO_REUSEPORT, &opt, sizeof(opt));
    
    address.sin_family = AF_INET;
    address.sin_addr.s_addr = INADDR_ANY;
    address.sin_port = htons(port);
    
    bind(server_fd, (struct sockaddr *)&address, sizeof(address));
    listen(server_fd, 10);
    
    printf("\n🚀 Metor AI & Tensor Engine live on http://localhost:%d\n", port);
    
    while(1) {
        current_client_socket = accept(server_fd, NULL, NULL);
        memset(global_request_body, 0, sizeof(global_request_body));
        read(current_client_socket, global_request_body, sizeof(global_request_body));
        
        handle_req();
        
        close(current_client_socket);
        current_client_socket = 0;
    }
    return 0.0;
}
    "#;

    fs::write("metor_core.c", core_c_code).unwrap();
    
    std::process::Command::new("cc")
        .arg("-c").arg("metor_core.c").arg("-o").arg("metor_core.o")
        .status().unwrap();

    let exe_name = output_name.unwrap_or("app");
    let mut linker_command = std::process::Command::new("cc");
    
    for obj in &object_files {
        linker_command.arg(obj);
    }
    linker_command.arg("metor_core.o").arg("-o").arg(exe_name);

    let status = linker_command.status().unwrap();

    if !status.success() {
        return Err(crate::error::report_error("Linker", "Failed to link executable with dependencies."));
    }

    // Cleanup temporary object files
    let _ = fs::remove_file(main_obj_path);
    let _ = fs::remove_file("metor_core.c");
    let _ = fs::remove_file("metor_core.o");
    if Path::new("metos_modules").exists() {
        if let Ok(entries) = fs::read_dir("metos_modules") {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) == Some("o") {
                    let _ = fs::remove_file(path);
                }
            }
        }
    }

    Ok(())
}