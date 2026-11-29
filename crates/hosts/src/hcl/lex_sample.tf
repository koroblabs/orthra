# Buckets for the logs.
terraform {
  required_version = ">= 1.5"
}

provider "aws" {
  region = "us-east-1"
}

variable "region" {
  description = "The region of the bucket"
  default     = "eu-west-1"
}

locals {
  bucket_name = "my-${var.region}-logs"
  tags        = { Name = "shared logs" }
}

resource "aws_s3_bucket" "logs" {
  bucket = local.bucket_name // the name
  tags   = { Name = "logs\nbucket" }
  /* a block comment */
  user_data = <<-EOT
    #!/bin/bash
    echo ${var.region}
  EOT
  note = <<EOT
    A heredoc that is prose.
  EOT
}

output "bucket_arn" {
  description = <<-EOT
    The ARN of the bucket.
  EOT
  value = aws_s3_bucket.logs.arn
}
