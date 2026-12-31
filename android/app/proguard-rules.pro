# Keep JNI bridge contract when R8/ProGuard shrinking is enabled.
-keep class app.flickycut.NativeBridge { *; }
-keep class app.flickycut.NativeBridge$* { *; }
