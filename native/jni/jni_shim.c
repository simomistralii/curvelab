/* JNI boundary. All logic lives in the Rust core; this only moves strings
 * across the boundary so the Rust side needs no JNI headers or crates. */
#include <jni.h>
#include <string.h>
#include <stddef.h>

extern long cl_call(int op, const unsigned char *in, size_t in_len,
                    unsigned char *out, size_t out_cap);

/* One buffer per thread, not one for the whole library. The app calls into the
 * core from the UI thread, from Dispatchers.Default, from the attack service
 * and from the WorkManager worker, and a single shared buffer means two calls
 * in flight overwrite each other's answer. 256 KB is far above the largest
 * answer any op produces: op 17 at the full MAX_SCAN of 100 rows is about
 * 50 KB, since each row carries three addresses twice over (once as JSON and
 * once in the CSV field), and the selftest list is about 22 KB. */
static _Thread_local char out_buf[1 << 18];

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
