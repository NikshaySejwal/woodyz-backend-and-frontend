variable "aws_region" {
  description = "Selected AWS Region for all Regional resources."
  type        = string
  default     = "ap-south-1"
}

variable "aws_profile" {
  description = "Optional local AWS CLI profile (leave null in GitHub Actions OIDC)."
  type        = string
  default     = null
}

variable "project_name" {
  type    = string
  default = "woodyz"
}

variable "environment" {
  type    = string
  default = "preview"
}

variable "lambda_zip_path" {
  description = "Path to cargo-lambda ARM64 bootstrap.zip artifact."
  type        = string
  default     = "../backend-rust/target/lambda/woodyz-backend-rust/bootstrap.zip"
}

variable "frontend_origin" {
  description = "Exact allowed CORS origin (no wildcard)."
  type        = string
  default     = "https://woodyz.in"
}

variable "cors_allow_http_localhost" {
  description = "Allow http://localhost:3000 for local testing (disable in production)."
  type        = bool
  default     = false
}

variable "deletion_protection_enabled" {
  description = "Protect DynamoDB table from accidental deletion (enable for production)."
  type        = bool
  default     = false
}

variable "cloudfront_enabled" {
  description = "Front Lambda Function URL with CloudFront + X-Origin-Verify (requires AWS Support CloudFront verification on new projects)."
  type        = bool
  default     = false
}

variable "dynamodb_read_capacity" {
  description = "Base table RCU (keep sum of all tables + GSIs <= 25 for Always Free)."
  type        = number
  default     = 20
}

variable "dynamodb_write_capacity" {
  description = "Base table WCU (keep sum of all tables + GSIs <= 25 for Always Free)."
  type        = number
  default     = 20
}

variable "dynamodb_gsi1_read_capacity" {
  description = "GSI1 RCU (keep sum of all tables + GSIs <= 25 for Always Free)."
  type        = number
  default     = 5
}

variable "dynamodb_gsi1_write_capacity" {
  description = "GSI1 WCU (keep sum of all tables + GSIs <= 25 for Always Free)."
  type        = number
  default     = 5
}
