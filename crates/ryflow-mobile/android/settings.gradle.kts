// Écrit par RYFLOW : refait à chaque `ryflow build --target android`.
pluginManagement { repositories { google(); mavenCentral() } }
dependencyResolutionManagement { repositories { google(); mavenCentral() } }
rootProject.name = "{{dossier}}"
include(":app")
