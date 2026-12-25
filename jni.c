#include <jni.h>
#include <stddef.h>
#include <stdint.h>

/* exported by engine_core.rs / search.rs */
uint8_t *buffer(void);
uint32_t search(size_t len, double ms);
void clear(void);
int32_t info(size_t i);

#define BUF_SIZE 16384

JNIEXPORT jint JNICALL Java_com_markchess_bot_Engine_search(JNIEnv *env, jclass c, jbyteArray fens, jdouble ms) {
    jsize len = (*env)->GetArrayLength(env, fens), from = 0;
    if (len > BUF_SIZE) { from = len - BUF_SIZE; len = BUF_SIZE; } /* the current position is last */
    (*env)->GetByteArrayRegion(env, fens, from, len, (jbyte *)buffer());
    return (jint)search((size_t)len, ms);
}
JNIEXPORT void JNICALL Java_com_markchess_bot_Engine_clear(JNIEnv *env, jclass c) { clear(); }
JNIEXPORT jint JNICALL Java_com_markchess_bot_Engine_info(JNIEnv *env, jclass c, jint i) { return info((size_t)i); }
