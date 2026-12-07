#include <jni.h>
#include <stdlib.h>
#include "wang_host.h"

static const char *wj_string(JNIEnv *env, jstring value) {
    if (value == NULL) return NULL;
    return (*env)->GetStringUTFChars(env, value, NULL);
}

static void wj_release(JNIEnv *env, jstring value, const char *text) {
    if (value != NULL && text != NULL) (*env)->ReleaseStringUTFChars(env, value, text);
}

JNIEXPORT jint JNICALL Java_com_neko233_wang_WangHost_wangHostAbiVersion(JNIEnv *env, jclass cls) {
    (void)env; (void)cls;
    return (jint)wang_host_abi_version();
}

JNIEXPORT jint JNICALL Java_com_neko233_wang_WangHost_wangHostRun(JNIEnv *env, jclass cls, jstring path) {
    (void)cls;
    const char *text = wj_string(env, path);
    if (text == NULL) return 1;
    int result = wang_host_run(text);
    wj_release(env, path, text);
    return result;
}

JNIEXPORT jint JNICALL Java_com_neko233_wang_WangHost_wangHostRunWatch(JNIEnv *env, jclass cls, jstring path) {
    (void)cls;
    const char *text = wj_string(env, path);
    if (text == NULL) return 1;
    int result = wang_host_run_watch(text);
    wj_release(env, path, text);
    return result;
}
