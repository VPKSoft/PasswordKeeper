#!/bin/sh

npm install
mkdir ./dist
cargo install --path ./src-tauri
