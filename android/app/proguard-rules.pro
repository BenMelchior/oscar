# kotlinx.serialization keeps its generated serializers on the companion; R8
# strips them otherwise and every response fails to decode in release only.
-keepattributes *Annotation*, InnerClasses
-dontnote kotlinx.serialization.**

-keepclassmembers class lu.osc.oscar.data.model.** {
    *** Companion;
}
-keepclasseswithmembers class lu.osc.oscar.data.model.** {
    kotlinx.serialization.KSerializer serializer(...);
}

# Type-safe Navigation routes are resolved through their generated serializers at runtime.
-keepclassmembers class lu.osc.oscar.ui.navigation.** {
    *** Companion;
}
-keepclasseswithmembers class lu.osc.oscar.ui.navigation.** {
    kotlinx.serialization.KSerializer serializer(...);
}
