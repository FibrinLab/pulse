#!/bin/bash
set -e

# Build Next.js frontend (requires Node.js)
echo "Building Next.js frontend..."
cd pulse-web
if command -v node &> /dev/null; then
    npm install
    npm run build
else
    echo "ERROR: Node.js not found. Please install Node.js or use a build environment that includes it."
    echo "For Render deployment, you may need to use a custom Dockerfile or ensure Node.js is available."
    exit 1
fi
cd ..

# Build Rust backend
echo "Building Rust backend..."
cd pulse-core
cargo build --release
cd ..

echo "Build complete!"
