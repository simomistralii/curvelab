/* JNI boundary. All logic lives in the Rust core; this only moves strings
 * across the boundary so the Rust side needs no JNI headers or crates. */
#include <jni.h>
#include <string.h>
#include <stddef.h>

extern long cl_call(int op, const unsigned char *in, size_t in_len,
                    unsigned char *out, size_t out_cap);

static char out_buf[1 << 20];

JNIEXPORT jstring JNICALL
Java_dev_simomistralii_curvelab_core_Native_nativeCall(JNIEnv *env, jclass cls, jint op, jstring in)
{
    const char *s = NULL;
    if (in != NULL) {
        s = (*env)->GetStringUTFChars(env, in, NULL);
        if (s == NULL) return NULL;
    }
    long n = cl_call((int)op, (const unsigned char *)s, s ? strlen(s) : 0,
                     (unsigned char *)out_buf, sizeof(out_buf) - 1);
    if (s != NULL) (*env)->ReleaseStringUTFChars(env, in, s);
    if (n < 0) {
        return (*env)->NewStringUTF(env, "{\"ok\":false,\"error\":\"output buffer too small\"}");
    }
    out_buf[n] = 0;
    return (*env)->NewStringUTF(env, out_buf);
}
