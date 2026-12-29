# Vasak Forum Service

Backend API for the VasakOS Forum, built with Rust, Axum, SQLx, and PostgreSQL.

## Tech Stack

- **Framework**: Axum 0.7 (Tokio-based)
- **Database**: PostgreSQL with SQLx (compile-time checked queries)
- **Auth**: JWT (stateless, multi-instance ready)
- **Serialization**: Serde
- **API Docs**: utoipa (OpenAPI/Swagger)
- **Observability**: tracing + OpenTelemetry
- **Real-time**: WebSocket (Phase 4)

## Quick Start

### Prerequisites

- Rust 1.75+
- PostgreSQL 16+
- Redis 7+ (optional, for sessions/caching)

### Development Setup

```bash
# Start dependencies
docker-compose up -d

# Copy environment
cp .env.example .env
# Edit .env with your settings

# Run migrations
sqlx database create
sqlx migrate run

# Run server
cargo run
```

Server starts at `http://localhost:3000`
Swagger UI at `http://localhost:3000/swagger-ui`

### Environment Variables

See `.env.example` for all options. Key variables:

| Variable | Description |
|----------|-------------|
| `APP_DATABASE__URL` | PostgreSQL connection string |
| `APP_JWT__SECRET` | **Must change in production** - min 32 chars |
| `APP_CORS__ALLOWED_ORIGINS` | Frontend origins |
| `APP_EMAIL__SMTP_*` | Email configuration for verification |

## API Endpoints

### WebSocket (Real-time)

```
GET /api/ws?token=<JWT>
```

**Authentication**: Bearer token in Authorization header or `?token=` query param

**Client Messages**:
- `SubscribeThread { thread_id }` - Subscribe to thread updates
- `UnsubscribeThread { thread_id }` - Unsubscribe from thread
- `SubscribeNotifications` - Subscribe to user notifications
- `Ping` - Heartbeat

**Server Messages**:
- `PostReactionAdded` - New reaction on a post
- `ThreadReactionAdded` - New reaction on a thread
- `NewPost` - New post in subscribed thread
- `Notification` - New notification for user
- `NotificationSummary` - Unread count update
- `ThreadWatchStatus` / `UserWatchStatus` - Watch status changes
- `Pong` - Heartbeat response
- `Error` - Error message
- `Subscribed` / `Unsubscribed` - Subscription confirmations

## API Endpoints

### Authentication
- `POST /api/auth/register` - Register new user
- `POST /api/auth/login` - Login
- `POST /api/auth/refresh` - Refresh access token
- `GET /api/auth/me` - Current user profile
- `PUT /api/auth/me` - Update profile
- `PUT /api/auth/password` - Change password

### Categories
- `GET /api/categories` - List categories (with stats: `?with_stats=true`)
- `POST /api/categories` - Create category (admin/moderator)
- `GET /api/categories/{id}` - Get category
- `PUT /api/categories/{id}` - Update category (admin/moderator)
- `DELETE /api/categories/{id}` - Delete category (admin)

### Threads
- `GET /api/threads` - List threads (pagination, filter by category, sort)
- `POST /api/threads` - Create thread
- `GET /api/threads/{id}` - Get thread
- `GET /api/threads/by-slug/{category_slug}/{thread_slug}` - Get by slug
- `PUT /api/threads/{id}` - Update thread (author or mod/admin)
- `DELETE /api/threads/{id}` - Delete thread (author or mod/admin)

### Posts
- `GET /api/threads/{thread_id}/posts` - List posts (paginated)
- `POST /api/threads/{thread_id}/posts` - Create post
- `PUT /api/posts/{id}` - Update post (author or mod/admin)
- `DELETE /api/posts/{id}` - Delete post (author or mod/admin)
- `POST /api/posts/{id}/solution` - Mark as solution (thread author or mod/admin)
- `DELETE /api/posts/{id}/solution` - Unmark solution

### Users (mod/admin)

- `GET /api/users` - List users (pagination, filter by `role`, `is_active`)
- `PUT /api/users/{id}` - Change role and/or active state (admin only, not yourself)

### Reports

- `POST /api/reports` - Report a thread or post (`target_type`, `target_id`, `reason`)
- `GET /api/reports` - List reports (mod/admin, filter by `status`)
- `PUT /api/reports/{id}/resolve` - Resolve a report (mod/admin, optional `resolution_note`)

## Database Schema

```sql
users -> categories -> threads -> posts
```

Key features:
- UUID primary keys
- Soft deletes via `is_active` flags
- Optimistic locking via `updated_at`
- Full-text search ready (add tsvector column)
- Triggers for `updated_at` maintenance

## Testing

```bash
# Unit tests
cargo test

# Integration tests (requires running postgres)
cargo test --test integration
```

## Deployment

### Docker

```dockerfile
FROM rust:1.75 as builder
WORKDIR /app
COPY . .
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y libpq5 ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/vasak-forum-service /usr/local/bin/
COPY config /config
EXPOSE 3000
CMD ["vasak-forum-service"]
```

### Systemd

```ini
[Unit]
Description=Vasak Forum Service
After=network.target postgresql.service redis.service

[Service]
Type=simple
User=vasak-forum
WorkingDirectory=/opt/vasak-forum-service
Environment=CONFIG_DIR=/etc/vasak-forum-service
ExecStart=/usr/local/bin/vasak-forum-service
Restart=on-failure

[Install]
WantedBy=multi-user.target
```

## Project Structure

```
src/
├── config/           # Configuration loading
├── domain/
│   └── models.rs     # Domain models & DTOs
├── infrastructure/
│   ├── database/     # SQLx repositories
│   └── auth/         # JWT + password hashing
├── application/
│   ├── services/     # Business logic
│   ├── handlers/     # HTTP handlers
│   └── dtos/         # Request/Response DTOs
└── presentation/
    ├── routes/       # Router + OpenAPI
    ├── middleware/   # CORS, compression, etc.
    └── extractors/   # Auth, pagination extractors
```

## License

MIT OR Apache-2.0
