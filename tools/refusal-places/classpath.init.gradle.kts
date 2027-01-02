// Prints the jars Spotless runs google-java-format from, with the version oracle/build.gradle.kts names.
allprojects {
    tasks.register("formatterClasspath") {
        val versions = Regex("""googleJavaFormat\("([^"]+)"\)""").findAll(buildFile.readText()).map { it.groupValues[1] }.toSet()
        val formatter = dependencies.create("com.google.googlejavaformat:google-java-format:${versions.single()}")
        val jars = configurations.detachedConfiguration(formatter).apply {
            attributes {
                attribute(Usage.USAGE_ATTRIBUTE, objects.named(Usage.JAVA_RUNTIME))
                attribute(TargetJvmEnvironment.TARGET_JVM_ENVIRONMENT_ATTRIBUTE, objects.named(TargetJvmEnvironment.STANDARD_JVM))
            }
        }
        doLast { println(jars.asPath) }
    }
}
