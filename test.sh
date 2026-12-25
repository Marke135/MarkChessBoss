#!/bin/sh
# Runs the JNI bridge on the computer (Linux, needs a JDK): sh android/test.sh
set -e
cd "$(dirname "$0")/.."
: "${RUSTC:=rustc}" "${JAVA_HOME:=$(dirname "$(dirname "$(readlink -f "$(command -v javac)")")")}"
out=$(mktemp -d)
$RUSTC --edition 2021 -C opt-level=3 -C panic=abort --crate-type staticlib engine_core.rs -o "$out/libmcb.a"
cc -O2 -shared -fPIC -I"$JAVA_HOME/include" -I"$JAVA_HOME/include/linux" android/jni/jni.c "$out/libmcb.a" -o "$out/libengine.so" -lpthread -ldl -lm
javac -d "$out" android/app/src/main/java/com/markchess/bot/Engine.java android/test/EngineTest.java
java -Djava.library.path="$out" -cp "$out" com.markchess.bot.EngineTest
