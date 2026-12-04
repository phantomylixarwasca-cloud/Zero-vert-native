#include <jni.h>
#include <EGL/egl.h>
#include <EGL/eglext.h>
#include <stdint.h>
#include <string.h>
/* Query the app's own current EGL draw surface. Never replace EGL or the game engine. */
JNIEXPORT jlongArray JNICALL Java_com_zerosievert_test_ModernHud_readEglFrame(JNIEnv *env,jclass cls) {
    (void)cls;
    EGLDisplay d=eglGetCurrentDisplay();
    EGLSurface surface=eglGetCurrentSurface(EGL_DRAW);
    if(d==EGL_NO_DISPLAY||surface==EGL_NO_SURFACE)return NULL;
    const char *extensions=eglQueryString(d,EGL_EXTENSIONS);
    if(!extensions||!strstr(extensions,"EGL_ANDROID_get_frame_timestamps"))return NULL;
    PFNEGLGETNEXTFRAMEIDANDROIDPROC getid=(PFNEGLGETNEXTFRAMEIDANDROIDPROC)eglGetProcAddress("eglGetNextFrameIdANDROID");
    if(!getid)return NULL;
    EGLuint64KHR id=0;
    if(!getid(d,surface,&id))return NULL;
    jlong values[2]={(jlong)(uintptr_t)surface,(jlong)id};
    jlongArray result=(*env)->NewLongArray(env,2);
    if(result)(*env)->SetLongArrayRegion(env,result,0,2,values);
    return result;
}
