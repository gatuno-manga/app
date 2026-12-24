# Shipped with the library so an app that minifies keeps what native code looks up by name.

# rustls-platform-verifier: the Rust side finds these classes through JNI.
-keep, includedescriptorclasses class org.rustls.platformverifier.** { *; }

# JNI export that hands the Android Context to the verifier.
-keepclasseswithmembers class com.gatuno.core.PlatformVerifier {
    native <methods>;
}

# UniFFI bindings: JNA reflects over the generated structures and callbacks.
-keep class com.gatuno.core.ffi.** { *; }
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-dontwarn java.awt.**

# JNA reads @FieldOrder of the generated structures reflectively; keep the attributes R8 would drop.
-keepattributes RuntimeVisibleAnnotations,InnerClasses,Signature
