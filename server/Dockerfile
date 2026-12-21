FROM mcr.microsoft.com/dotnet/sdk:10.0 AS build
WORKDIR /source
COPY . .
RUN dotnet publish src/PasswordKeeper.Server -c Release -o /app

FROM mcr.microsoft.com/dotnet/aspnet:10.0-noble-chiseled
WORKDIR /app
COPY --from=build /app .
# Listens on port 8080, as a user without administrator rights
ENTRYPOINT ["dotnet", "PasswordKeeper.Server.dll"]
