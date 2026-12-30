data "aws_caller_identity" "current" {}

locals {
  name_prefix        = "${var.project_name}-${var.environment}"
  function_name      = "${local.name_prefix}-api"
  schedule_name      = "${local.name_prefix}-daily-cleanup"
  ssm_prefix         = "/${var.project_name}/${var.environment}"
  uploads_bucket_arn = aws_s3_bucket.uploads.arn
  function_url_host  = replace(replace(aws_lambda_function_url.api.function_url, "https://", ""), "/", "")
  lambda_base_env = {
    DB_BACKEND                    = "dynamodb"
    DYNAMODB_TABLE                = aws_dynamodb_table.main.name
    S3_BUCKET                     = aws_s3_bucket.uploads.bucket
    S3_KEY_PREFIX                 = "uploads"
    APP_JWT_SECRET                = random_password.jwt_secret.result
    SUPPORT_ENCRYPTION_KEY        = random_password.support_encryption_key.result
    FRONTEND_ORIGIN               = var.frontend_origin
    APP_CORS_ALLOW_HTTP_LOCALHOST = var.cors_allow_http_localhost ? "true" : "false"
    APP_COMMERCE_ENABLED          = "false"
    APP_RATE_LIMIT_ENABLED        = "true"
    EMAIL_FROM                    = "noreply@woodyz.in"
    APP_AUDIT_RETENTION_DAYS      = "365"
    RUST_LOG                      = "info"
  }
  lambda_env = var.cloudfront_enabled ? merge(local.lambda_base_env, {
    ORIGIN_VERIFY_SECRET = random_password.origin_verify_secret.result
  }) : local.lambda_base_env
}

# --- Runtime secrets generated locally into state & SSM SecureString (never committed) ---

resource "random_password" "jwt_secret" {
  length  = 48
  special = false
}

resource "random_password" "support_encryption_key" {
  length  = 48
  special = false
}

resource "random_password" "origin_verify_secret" {
  length  = 48
  special = false
}

resource "random_password" "bootstrap_admin_password" {
  length  = 24
  special = true
  # Keep shell-friendly characters so env injection avoids quoting surprises.
  override_special = "-_!@#"
}

resource "aws_ssm_parameter" "jwt_secret" {
  name  = "${local.ssm_prefix}/APP_JWT_SECRET"
  type  = "SecureString"
  value = random_password.jwt_secret.result
}

resource "aws_ssm_parameter" "support_encryption_key" {
  name  = "${local.ssm_prefix}/SUPPORT_ENCRYPTION_KEY"
  type  = "SecureString"
  value = random_password.support_encryption_key.result
}

resource "aws_ssm_parameter" "origin_verify_secret" {
  name  = "${local.ssm_prefix}/ORIGIN_VERIFY_SECRET"
  type  = "SecureString"
  value = random_password.origin_verify_secret.result
}

resource "aws_ssm_parameter" "bootstrap_admin_password" {
  name  = "${local.ssm_prefix}/BOOTSTRAP_ADMIN_PASSWORD"
  type  = "SecureString"
  value = random_password.bootstrap_admin_password.result
}

# --- Amazon DynamoDB (single-Region, single-table, Always Free 25 RCU/25 WCU + 25 GB) ---

resource "aws_dynamodb_table" "main" {
  name                        = "${local.name_prefix}-data"
  billing_mode                = "PROVISIONED"
  read_capacity               = var.dynamodb_read_capacity
  write_capacity              = var.dynamodb_write_capacity
  hash_key                    = "PK"
  range_key                   = "SK"
  deletion_protection_enabled = var.deletion_protection_enabled

  attribute {
    name = "PK"
    type = "S"
  }

  attribute {
    name = "SK"
    type = "S"
  }

  attribute {
    name = "GSI1PK"
    type = "S"
  }

  attribute {
    name = "GSI1SK"
    type = "S"
  }

  global_secondary_index {
    name            = "GSI1"
    hash_key        = "GSI1PK"
    range_key       = "GSI1SK"
    projection_type = "ALL"
    read_capacity   = var.dynamodb_gsi1_read_capacity
    write_capacity  = var.dynamodb_gsi1_write_capacity
  }

  ttl {
    attribute_name = "ttl_epoch"
    enabled        = true
  }

  server_side_encryption {
    enabled = true
  }

  tags = {
    Name = "${local.name_prefix}-data"
  }
}

# --- Private S3 bucket for sanitized product images ---

resource "aws_s3_bucket" "uploads" {
  bucket = "${local.name_prefix}-${data.aws_caller_identity.current.account_id}-uploads"
}

resource "aws_s3_bucket_public_access_block" "uploads" {
  bucket                  = aws_s3_bucket.uploads.id
  block_public_acls       = true
  block_public_policy     = true
  ignore_public_acls      = true
  restrict_public_buckets = true
}

resource "aws_s3_bucket_server_side_encryption_configuration" "uploads" {
  bucket = aws_s3_bucket.uploads.id

  rule {
    apply_server_side_encryption_by_default {
      sse_algorithm = "AES256"
    }
  }
}

resource "aws_s3_bucket_lifecycle_configuration" "uploads" {
  bucket = aws_s3_bucket.uploads.id

  rule {
    id     = "abort-incomplete-multipart-uploads"
    status = "Enabled"

    filter {}

    abort_incomplete_multipart_upload {
      days_after_initiation = 1
    }
  }
}

# --- CloudWatch Logs (14-day retention) ---

resource "aws_cloudwatch_log_group" "api" {
  name              = "/aws/lambda/${local.function_name}"
  retention_in_days = 14
}

# --- Least-privilege Lambda execution role ---

data "aws_iam_policy_document" "lambda_assume" {
  statement {
    effect  = "Allow"
    actions = ["sts:AssumeRole"]

    principals {
      type        = "Service"
      identifiers = ["lambda.amazonaws.com"]
    }

    condition {
      test     = "StringEquals"
      variable = "aws:SourceAccount"
      values   = [data.aws_caller_identity.current.account_id]
    }

    condition {
      test     = "ArnLike"
      variable = "aws:SourceArn"
      values   = ["arn:aws:lambda:${var.aws_region}:${data.aws_caller_identity.current.account_id}:function:${local.function_name}"]
    }
  }
}

resource "aws_iam_role" "lambda_exec" {
  name               = "${local.name_prefix}-lambda-exec"
  assume_role_policy = data.aws_iam_policy_document.lambda_assume.json
}

data "aws_iam_policy_document" "lambda_permissions" {
  statement {
    sid    = "WriteFunctionLogs"
    effect = "Allow"
    actions = [
      "logs:CreateLogStream",
      "logs:PutLogEvents",
    ]
    resources = ["${aws_cloudwatch_log_group.api.arn}:*"]
  }

  statement {
    sid    = "AccessDynamoDbTable"
    effect = "Allow"
    actions = [
      "dynamodb:GetItem",
      "dynamodb:PutItem",
      "dynamodb:UpdateItem",
      "dynamodb:DeleteItem",
      "dynamodb:BatchGetItem",
      "dynamodb:Query",
      "dynamodb:DescribeTable",
      "dynamodb:ConditionCheckItem",
    ]
    resources = [
      aws_dynamodb_table.main.arn,
      "${aws_dynamodb_table.main.arn}/index/*",
    ]
  }

  statement {
    sid    = "ProductImageObjects"
    effect = "Allow"
    actions = [
      "s3:GetObject",
      "s3:PutObject",
    ]
    resources = ["${local.uploads_bucket_arn}/uploads/*"]
  }
}

resource "aws_iam_role_policy" "lambda_permissions" {
  name   = "${local.name_prefix}-lambda-permissions"
  role   = aws_iam_role.lambda_exec.id
  policy = data.aws_iam_policy_document.lambda_permissions.json
}

# --- Rust Lambda (arm64, provided.al2023) + Function URL ---

resource "aws_lambda_function" "api" {
  function_name    = local.function_name
  role             = aws_iam_role.lambda_exec.arn
  runtime          = "provided.al2023"
  architectures    = ["arm64"]
  handler          = "bootstrap"
  filename         = var.lambda_zip_path
  source_code_hash = filebase64sha256(var.lambda_zip_path)
  memory_size      = 256
  timeout          = 30

  environment {
    variables = local.lambda_env
  }

  depends_on = [
    aws_cloudwatch_log_group.api,
    aws_iam_role_policy.lambda_permissions,
  ]
}

resource "aws_lambda_function_url" "api" {
  function_name      = aws_lambda_function.api.function_name
  authorization_type = "NONE"
}

resource "aws_lambda_permission" "function_url_public" {
  statement_id           = "AllowFunctionURLInvoke"
  action                 = "lambda:InvokeFunctionUrl"
  function_name          = aws_lambda_function.api.function_name
  principal              = "*"
  function_url_auth_type = "NONE"
}

# --- CloudFront front door (default *.cloudfront.net cert for preview; injects X-Origin-Verify) ---

data "aws_cloudfront_cache_policy" "caching_disabled" {
  count = var.cloudfront_enabled ? 1 : 0
  name  = "Managed-CachingDisabled"
}

data "aws_cloudfront_origin_request_policy" "all_viewer_except_host" {
  count = var.cloudfront_enabled ? 1 : 0
  name  = "Managed-AllViewerExceptHostHeader"
}

resource "aws_cloudfront_distribution" "api" {
  count           = var.cloudfront_enabled ? 1 : 0
  enabled         = true
  is_ipv6_enabled = true
  comment         = "${local.name_prefix} Rust API front door"

  origin {
    domain_name = local.function_url_host
    origin_id   = "lambda-api"

    custom_origin_config {
      http_port              = 80
      https_port             = 443
      origin_protocol_policy = "https-only"
      origin_ssl_protocols   = ["TLSv1.2"]
    }

    custom_header {
      name  = "X-Origin-Verify"
      value = random_password.origin_verify_secret.result
    }
  }

  default_cache_behavior {
    target_origin_id         = "lambda-api"
    viewer_protocol_policy   = "redirect-to-https"
    allowed_methods          = ["DELETE", "GET", "HEAD", "OPTIONS", "PATCH", "POST", "PUT"]
    cached_methods           = ["GET", "HEAD", "OPTIONS"]
    compress                 = true
    cache_policy_id          = data.aws_cloudfront_cache_policy.caching_disabled[0].id
    origin_request_policy_id = data.aws_cloudfront_origin_request_policy.all_viewer_except_host[0].id
  }

  restrictions {
    geo_restriction {
      restriction_type = "none"
    }
  }

  viewer_certificate {
    cloudfront_default_certificate = true
  }
}

# --- EventBridge Scheduler daily cleanup (replaces Java @Scheduled 0 0 2 * * *) ---

data "aws_iam_policy_document" "scheduler_assume" {
  statement {
    effect  = "Allow"
    actions = ["sts:AssumeRole"]

    principals {
      type        = "Service"
      identifiers = ["scheduler.amazonaws.com"]
    }

    condition {
      test     = "StringEquals"
      variable = "aws:SourceAccount"
      values   = [data.aws_caller_identity.current.account_id]
    }

    condition {
      test     = "StringEquals"
      variable = "aws:SourceArn"
      values   = ["arn:aws:scheduler:${var.aws_region}:${data.aws_caller_identity.current.account_id}:schedule-group/default"]
    }
  }
}

resource "aws_iam_role" "scheduler_exec" {
  name               = "${local.name_prefix}-scheduler-exec"
  assume_role_policy = data.aws_iam_policy_document.scheduler_assume.json
}

data "aws_iam_policy_document" "scheduler_permissions" {
  statement {
    sid       = "InvokeCleanupLambda"
    effect    = "Allow"
    actions   = ["lambda:InvokeFunction"]
    resources = [aws_lambda_function.api.arn]
  }
}

resource "aws_iam_role_policy" "scheduler_permissions" {
  name   = "${local.name_prefix}-scheduler-permissions"
  role   = aws_iam_role.scheduler_exec.id
  policy = data.aws_iam_policy_document.scheduler_permissions.json
}

resource "aws_scheduler_schedule" "daily_cleanup" {
  name                         = local.schedule_name
  schedule_expression          = "cron(0 2 * * ? *)"
  schedule_expression_timezone = "Asia/Kolkata"

  flexible_time_window {
    mode = "OFF"
  }

  target {
    arn      = aws_lambda_function.api.arn
    role_arn = aws_iam_role.scheduler_exec.arn
    input    = jsonencode({ job = "cleanup" })
  }

  depends_on = [aws_iam_role_policy.scheduler_permissions]
}
