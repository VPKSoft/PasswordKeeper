FROM mcr.microsoft.com/dotnet/sdk:10.0 AS build
WORKDIR /source
COPY . .
RUN dotnet publish src/PasswordKeeper.Server -c Release -o /app && mkdir -p /empty/key /empty/certificate

FROM mcr.microsoft.com/dotnet/aspnet:10.0-noble-chiseled
WORKDIR /app
COPY --from=build /app .
# The volumes get their owner from these, as the server runs as a user without administrator rights
COPY --from=build --chown=$APP_UID:$APP_UID /empty/ /data/
VOLUME ["/data/key", "/data/certificate"]
ENV ASPNETCORE_HTTP_PORTS= \
    ASPNETCORE_HTTPS_PORTS=8443 \
    ServerKey__Folder=/data/key \
    ServerKey__CertificateFolder=/data/certificate
ENTRYPOINT ["dotnet", "PasswordKeeper.Server.dll"]
