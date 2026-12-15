// Like CVA6's miss handler, a group mixes single bits and long type names.
(* astli_fmt_regions *)
module cache_ports (
  // Requests
    output logic check_o,
    output cache_req_offset_t check_offset_o,
    output cache_nline_t check_nline_o,
    input logic hit_i,
    output cache_way_vector_t alloc_victim_way_o,
    output logic alloc_is_prefetch_o,
  // Response
    input logic valid_i,
    output logic ready_o
);
  logic check;
  cache_req_offset_t check_offset;
  cache_way_vector_t alloc_victim_way;
endmodule

// A numeric bound shares the colon and closing bracket of a wide expression.
module store_ports (
// > Store
output logic [CVA6Cfg.TRANS_ID_BITS-1:0] trans_id_o,
output logic [CVA6Cfg.VLEN-1:0] vaddr_o,
output logic [CVA6Cfg.PLEN-1:0] rvfi_mem_paddr_o,
output logic [31:0] tinst_o,
// > Debug
output logic [1:0] flags_o,
output logic [15:0] trace_o
);
  logic [`NUM_CHANNELS-1:0][`PAYLOAD_WIDTH-1:0] payload;
  logic [3:0][31:0] copy;
endmodule

// Assignment operators and formal arguments retain the ordinary limit.
module defaults (
  input logic a_i = 0,
  input logic very_long_default_i = 1,
  output logic y_o
);
  function automatic void sample(
      input logic scalar,
      input cache_req_offset_t offset,
      input cache_way_vector_t victim_way,
      input logic valid
  );
  endfunction
endmodule
