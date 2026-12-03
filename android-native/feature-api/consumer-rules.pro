# ServiceLoader instantiates feature entries reflectively; keep them if minification is turned on.
-keep class * implements com.gatuno.featureapi.FeatureEntry { <init>(); }
