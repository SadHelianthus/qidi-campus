#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
if [ "$(uname -s)" = Darwin ]; then
  mkdir -p bin
  swiftc -O -o bin/waybill.new native/Waybill.swift
  mv -f bin/waybill.new bin/waybill
fi
