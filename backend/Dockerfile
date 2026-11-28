# Use an official Maven image to build the application
FROM maven:3.9-eclipse-temurin-25 AS build
WORKDIR /app

# Copy Maven descriptor and source code
COPY pom.xml .
COPY src ./src

# -------------------------------------------------
# Add Maven settings with a mirror and retry settings
# -------------------------------------------------
RUN mkdir -p /root/.m2 && \
cat > /root/.m2/settings.xml <<'EOF'
<settings>
  <mirrors>
    <mirror>
      <id>central-mirror</id>
      <name>Central Mirror (fast)</name>
      <url>https://repo1.maven.org/maven2</url>
      <mirrorOf>central</mirrorOf>
    </mirror>
  </mirrors>
  <profiles>
    <profile>
      <id>retry</id>
      <properties>
        <http.retryHandler.count>5</http.retryHandler.count>
        <http.retryHandler.requestSentRetryEnabled>true</http.retryHandler.requestSentRetryEnabled>
      </properties>
    </profile>
  </profiles>
  <activeProfiles>
    <activeProfile>retry</activeProfile>
  </activeProfiles>
</settings>
EOF

# -------------------------------------------------
# Pre‑download all dependencies (offline cache)
# -------------------------------------------------
RUN mvn -B dependency:go-offline

# -------------------------------------------------
# Build the application (skip tests for speed)
# -------------------------------------------------
RUN for i in 1 2 3 4 5; do mvn -B clean package -DskipTests && exit 0; echo "retry $i"; sleep 20; done; exit 1

# -------------------------------------------------
# Runtime image
# -------------------------------------------------
FROM eclipse-temurin:25-jre-alpine
WORKDIR /app
COPY --from=build /app/target/*.jar app.jar
EXPOSE 8080
ENTRYPOINT ["java", "-jar", "app.jar"]
WORKDIR /app
COPY pom.xml .
COPY src ./src
RUN for i in 1 2 3 4 5; do mvn -B clean package -DskipTests && exit 0; echo "retry $i"; sleep 20; done; exit 1

# Use an official OpenJDK image to run the application
FROM eclipse-temurin:25-jre-alpine
WORKDIR /app
COPY --from=build /app/target/*.jar app.jar
EXPOSE 8080
ENTRYPOINT ["java", "-jar", "app.jar"]
